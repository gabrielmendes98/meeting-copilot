//! Privacy permissions: the Windows counterpart of `systemPreferences.getMediaAccessStatus`
//! and the System Settings links in `src/main.ts:1027-1041` / `src/permissions.ts`.
//!
//! Windows has no screen-recording permission, so `Screen` is always granted. The microphone is
//! governed by the capability consent store:
//! - policy `HKLM\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy\LetAppsAccessMicrophone = 2`
//!   (force deny) or `HKLM\...\ConsentStore\microphone\Value = Deny` ("Microphone access for this
//!   device is off", admin only) give `Restricted`;
//! - `HKCU\...\ConsentStore\microphone\Value = Deny` ("Allow apps to access your microphone") or
//!   `HKCU\...\ConsentStore\microphone\NonPackaged\Value = Deny` ("Allow desktop apps to access
//!   your microphone") give `Denied`;
//! - otherwise `Granted` (absent values mean the Windows default, allowed).

/// What the original called `PermissionKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionKind {
    Screen,
    Microphone,
    Speech,
}

impl PermissionKind {
    /// `"screen" | "microphone" | "speech"`; anything else is the original's "Unknown permission.".
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "screen" => Ok(Self::Screen),
            "microphone" => Ok(Self::Microphone),
            "speech" => Ok(Self::Speech),
            _ => Err("Unknown permission.".into()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Screen => "screen",
            Self::Microphone => "microphone",
            Self::Speech => "speech",
        }
    }
}

/// What the original called `PermissionStatus`, with the same strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionStatus {
    Granted,
    Denied,
    Restricted,
    NotDetermined,
    Unknown,
}

impl PermissionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Denied => "denied",
            Self::Restricted => "restricted",
            Self::NotDetermined => "not-determined",
            Self::Unknown => "unknown",
        }
    }
}

/// Windows wording of `src/main.ts:814` ("Allow microphone access in macOS System Settings →
/// Privacy & Security."), for when [`microphone_status`] is denied or restricted.
pub const MICROPHONE_DENIED_MESSAGE: &str = "Allow microphone access in Windows Settings → Privacy → Microphone.";

/// Status from the consent-store values (`None` = value absent). Pure; see the module docs.
pub fn microphone_status_from(
    policy_let_apps_access: Option<u32>,
    machine: Option<&str>,
    user: Option<&str>,
    user_desktop_apps: Option<&str>,
) -> PermissionStatus {
    let denies = |value: Option<&str>| value.is_some_and(|v| v.eq_ignore_ascii_case("deny"));
    if policy_let_apps_access == Some(2) || denies(machine) {
        PermissionStatus::Restricted
    } else if denies(user) || denies(user_desktop_apps) {
        PermissionStatus::Denied
    } else {
        PermissionStatus::Granted
    }
}

/// `systemPreferences.getMediaAccessStatus(kind)` on Windows. `Speech` (the macOS on-device
/// recognizer) has no Windows equivalent and is `Unknown`.
pub fn status(kind: PermissionKind) -> PermissionStatus {
    match kind {
        PermissionKind::Screen => {
            if cfg!(windows) {
                PermissionStatus::Granted
            } else {
                PermissionStatus::Unknown
            }
        }
        PermissionKind::Microphone => microphone_status(),
        PermissionKind::Speech => PermissionStatus::Unknown,
    }
}

/// The microphone privacy status for desktop apps such as Meeting Copilot.
pub fn microphone_status() -> PermissionStatus {
    imp::microphone_status()
}

/// The Settings page for `kind` (`ms-settings:` URI).
pub fn settings_uri(kind: PermissionKind) -> &'static str {
    match kind {
        PermissionKind::Microphone => "ms-settings:privacy-microphone",
        PermissionKind::Speech => "ms-settings:privacy-speech",
        PermissionKind::Screen => "ms-settings:privacy",
    }
}

/// Open the Windows Settings privacy page for `kind`.
pub fn open_privacy_settings(kind: PermissionKind) -> Result<(), String> {
    imp::open(settings_uri(kind))
}

#[cfg(windows)]
mod imp {
    use super::{PermissionStatus, microphone_status_from};
    use crate::win::{pcwstr, wide};
    use windows::Win32::System::Registry::*;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy";

    fn read(root: HKEY, path: &str, name: &str, flags: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
        let path = wide(path);
        let name = wide(name);
        let mut size = 0u32;
        let status = unsafe { RegGetValueW(root, pcwstr(&path), pcwstr(&name), flags, None, None, Some(&mut size)) };
        if status.is_err() {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        let status = unsafe {
            RegGetValueW(root, pcwstr(&path), pcwstr(&name), flags, None, Some(data.as_mut_ptr().cast()), Some(&mut size))
        };
        if status.is_err() {
            return None;
        }
        data.truncate(size as usize);
        Some(data)
    }

    fn read_string(root: HKEY, path: &str, name: &str) -> Option<String> {
        let data = read(root, path, name, RRF_RT_REG_SZ)?;
        let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        Some(String::from_utf16_lossy(&units[..end]))
    }

    fn read_dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
        let data = read(root, path, name, RRF_RT_REG_DWORD)?;
        Some(u32::from_le_bytes(data.get(..4)?.try_into().ok()?))
    }

    pub fn microphone_status() -> PermissionStatus {
        microphone_status_from(
            read_dword(HKEY_LOCAL_MACHINE, POLICY, "LetAppsAccessMicrophone"),
            read_string(HKEY_LOCAL_MACHINE, CONSENT, "Value").as_deref(),
            read_string(HKEY_CURRENT_USER, CONSENT, "Value").as_deref(),
            read_string(HKEY_CURRENT_USER, &format!(r"{CONSENT}\NonPackaged"), "Value").as_deref(),
        )
    }

    pub fn open(uri: &str) -> Result<(), String> {
        let verb = wide("open");
        let target = wide(uri);
        let result = unsafe { ShellExecuteW(None, pcwstr(&verb), pcwstr(&target), None, None, SW_SHOWNORMAL) };
        // ShellExecuteW reports success with a value greater than 32.
        if result.0 as isize > 32 { Ok(()) } else { Err("Could not open Windows Settings.".into()) }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::PermissionStatus;

    pub fn microphone_status() -> PermissionStatus {
        PermissionStatus::Unknown
    }

    pub fn open(_uri: &str) -> Result<(), String> {
        Err(crate::not_supported("Opening privacy settings"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consent_values_map_to_statuses() {
        use PermissionStatus::*;
        assert_eq!(microphone_status_from(None, None, None, None), Granted);
        assert_eq!(microphone_status_from(None, Some("Allow"), Some("Allow"), Some("Allow")), Granted);
        assert_eq!(microphone_status_from(None, Some("Allow"), Some("Deny"), Some("Allow")), Denied);
        assert_eq!(microphone_status_from(None, Some("Allow"), Some("Allow"), Some("Deny")), Denied);
        assert_eq!(microphone_status_from(None, Some("Deny"), Some("Allow"), None), Restricted);
        assert_eq!(microphone_status_from(Some(2), None, None, None), Restricted);
        assert_eq!(microphone_status_from(Some(1), None, None, None), Granted);
    }

    #[test]
    fn kinds_and_statuses_use_the_original_strings() {
        for kind in ["screen", "microphone", "speech"] {
            assert_eq!(PermissionKind::parse(kind).unwrap().as_str(), kind);
        }
        assert_eq!(PermissionKind::parse("camera").unwrap_err(), "Unknown permission.");
        assert_eq!(PermissionStatus::NotDetermined.as_str(), "not-determined");
        assert_eq!(settings_uri(PermissionKind::Microphone), "ms-settings:privacy-microphone");
    }

    #[cfg(windows)]
    #[test]
    fn this_machine_reports_a_status() {
        assert_ne!(status(PermissionKind::Microphone), PermissionStatus::NotDetermined);
        assert_eq!(status(PermissionKind::Screen), PermissionStatus::Granted);
    }
}
