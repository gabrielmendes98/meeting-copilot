import { t } from "@/lib/i18n";
import { shortcutLabel } from "@/lib/keys";
import { primaryLink } from "@/lib/links";
import { ButtonLink } from "./ButtonLink";
import { KeyCombo } from "./KeyCap";

/*
 * The one loud surface of the page, and its last word: the headline and the way
 * to get the app, and across from them the keys that start a session, drawn as
 * large as the headline. They go down once as the band comes into view.
 */
export function ClosingBand() {
    return (
        <section aria-labelledby="closing-title" className="band bg-signal text-night">
            <div className="wrap band-inner">
                <div>
                    <h2 id="closing-title" className="heading band-title">
                        {t("site.closing.title")}
                    </h2>
                    <ButtonLink href={primaryLink.href} tone="night" className="band-go">
                        {t(primaryLink.labelKey)}
                    </ButtonLink>
                </div>
                <div className="band-keys">
                    {/* A picture of the keys; the line below says them in words. */}
                    <div className="band-caps" aria-hidden="true">
                        <KeyCombo shortcut="HOTKEY" size="xl" />
                    </div>
                    <p className="band-note">
                        <span className="sr-only">{shortcutLabel("HOTKEY")} </span>
                        {t("site.closing.keys")}
                        <small>{t("site.closing.mac")}</small>
                    </p>
                </div>
            </div>
        </section>
    );
}
