import { env } from "./env";

const REPOSITORY = "https://github.com/gabrielmendes98/meeting-copilot";

/*
 * The page's one job. There is no release yet, so today the button leads to the
 * build steps and says so. With VITE_DOWNLOAD_URL set it becomes the download.
 * The label always says what the click does (README.md › Links).
 */
interface PrimaryLink {
    kind: "source" | "download";
    href: string;
    labelKey: string;
}

export const primaryLink: PrimaryLink = env.downloadUrl
    ? { kind: "download", href: env.downloadUrl, labelKey: "site.action.download" }
    : {
          kind: "source",
          href: `${REPOSITORY}/tree/rust-app/rust#build-and-run`,
          labelKey: "site.action.source",
      };

export const links = {
    repository: REPOSITORY,
} as const;

interface FooterLink {
    labelKey: string;
    /** `null` until the destination exists; a link without one is not rendered. */
    href: string | null;
}

export const footerLinks: readonly FooterLink[] = [
    { labelKey: primaryLink.labelKey, href: primaryLink.href },
    { labelKey: "site.action.github", href: links.repository },
    { labelKey: "site.footer.privacy", href: null },
    { labelKey: "site.footer.terms", href: null },
];

/** The sections of the page, for the footer. */
export const pageLinks: readonly { labelKey: string; href: string }[] = [
    { labelKey: "site.what.title", href: "#what" },
    { labelKey: "site.meeting.title", href: "#meeting" },
    { labelKey: "site.setup.title", href: "#setup" },
    { labelKey: "site.where.title", href: "#where" },
];
