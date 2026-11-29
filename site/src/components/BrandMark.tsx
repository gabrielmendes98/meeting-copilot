import { t } from "@/lib/i18n";

/** The app's icon and name. One place, so a new mark is one change. */
export function BrandMark() {
    return (
        <span className="flex items-center gap-2.5">
            <img src="/icon.png" alt="" width={28} height={28} className="size-7" />
            <span className="font-display text-[17px] leading-none font-semibold tracking-[-0.02em]">
                {t("site.brand.name")}
            </span>
        </span>
    );
}
