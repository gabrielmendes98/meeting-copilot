import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

interface ButtonLinkProps {
    href: string;
    /** `signal` on the page's dark surfaces; `night` on the signal band. */
    tone?: "signal" | "night";
    size?: "md" | "sm";
    className?: string;
    children: ReactNode;
}

const TONES = {
    signal: "bg-signal text-night hover:bg-signal-bright",
    night: "bg-night text-ink hover:bg-black focus-visible:outline-night",
} as const;

const SIZES = {
    md: "min-h-12 px-6 text-[16px]",
    sm: "min-h-10 px-4 text-[14px]",
} as const;

export function ButtonLink({
    href,
    tone = "signal",
    size = "md",
    className,
    children,
}: ButtonLinkProps) {
    return (
        <a
            href={href}
            className={cn(
                "btn inline-flex items-center justify-center rounded-[10px] leading-none font-semibold whitespace-nowrap",
                TONES[tone],
                SIZES[size],
                className,
            )}
        >
            {children}
        </a>
    );
}
