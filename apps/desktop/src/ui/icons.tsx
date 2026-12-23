import type { ReactNode, SVGProps } from "react";

function Line({ size = 16, children, ...rest }: SVGProps<SVGSVGElement> & { size?: number; children: ReactNode }) {
  return (
    <svg
      aria-hidden width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor"
      strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" {...rest}
    >
      {children}
    </svg>
  );
}

export const OverviewIcon = () => <Line><path d="M2 8h3M5 8c4 0 3-5 9-5M5 8h9M5 8c4 0 3 5 9 5" /></Line>;
export const RoutesIcon = () => (
  <Line>
    <circle cx="3.5" cy="12.5" r="1.7" />
    <circle cx="12.5" cy="3.5" r="1.7" />
    <path d="M5.2 12.5H11a2.2 2.2 0 0 0 0-4.5H5a2.2 2.2 0 0 1 0-4.5h5.8" />
  </Line>
);
export const ActivityIcon = () => <Line><path d="M1.5 8.5h3L6.5 3l3 10 2-4.5h3" /></Line>;
export const ServicesIcon = () => <Line><path d="M8 1.8l6 3-6 3-6-3ZM2 8l6 3 6-3M2 11.2l6 3 6-3" /></Line>;
export const SettingsIcon = () => (
  <Line>
    <path d="M2 4.5h6M12 4.5h2M2 11.5h2M8 11.5h6" />
    <circle cx="10" cy="4.5" r="1.9" />
    <circle cx="6" cy="11.5" r="1.9" />
  </Line>
);
export const PlusIcon = () => (
  <svg aria-hidden width="12" height="12" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
    <path d="M6 1.5v9M1.5 6h9" />
  </svg>
);
export const ChevronsIcon = () => (
  <svg aria-hidden width="10" height="14" viewBox="0 0 10 14" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
    <path d="M2 5l3-3 3 3M2 9l3 3 3-3" />
  </svg>
);
export const ChevronIcon = () => (
  <svg aria-hidden width="8" height="12" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
    <path d="M2 2l4 4-4 4" />
  </svg>
);
export const OverlapIcon = () => (
  <svg aria-hidden width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="var(--tx2)" strokeWidth="1.7" style={{ flex: "none" }}>
    <circle cx="7.5" cy="10" r="5.5" />
    <circle cx="12.5" cy="10" r="5.5" />
  </svg>
);
export const AlertIcon = ({ warn }: { warn?: boolean }) => (
  <svg aria-hidden width="20" height="20" viewBox="0 0 20 20" fill="none" stroke={warn ? "var(--warn)" : "var(--danger)"} strokeWidth="1.7" strokeLinecap="round" style={{ flex: "none" }}>
    <circle cx="10" cy="10" r="8" />
    <path d="M10 6v4.5M10 13.7v.1" />
  </svg>
);
export const PencilIcon = () => (
  <svg aria-hidden width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round">
    <path d="M9.5 2.5l2 2L5 11l-2.7.7L3 9Z" />
  </svg>
);
export const CheckIcon = () => (
  <svg role="img" aria-label="Done" width="22" height="22" viewBox="0 0 22 22" fill="none" style={{ flex: "none" }}>
    <circle cx="11" cy="11" r="10" fill="var(--ink)" />
    <path d="M6.8 11.3l2.9 2.9 5.5-6" stroke="var(--inktx)" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);
export const SpinIcon = () => (
  <svg className="spin" role="img" aria-label="Working" width="22" height="22" viewBox="0 0 34 34" fill="none" strokeWidth="4" strokeLinecap="round" style={{ flex: "none" }}>
    <circle cx="17" cy="17" r="14" stroke="var(--fill2)" />
    <path d="M17 3a14 14 0 0 1 14 14" stroke="currentColor" />
  </svg>
);
export const ShieldIcon = () => (
  <svg aria-hidden width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round">
    <path d="M6 1l4.2 1.5v3.2c0 2.5-1.7 4.3-4.2 5.3C3.5 10 1.8 8.2 1.8 5.7V2.5ZM4.2 6l1.3 1.3L8 4.8" />
  </svg>
);
export const BackIcon = () => (
  <svg aria-hidden width="9" height="14" viewBox="0 0 9 14" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
    <path d="M7 2L2 7l5 5" />
  </svg>
);
export const TickIcon = () => (
  <svg aria-hidden width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
    <path d="M2 6.5l2.7 2.7L10 3" />
  </svg>
);
export const DeviceIcon = ({ label }: { label: string }) => (
  <svg role="img" aria-label={label} width="52" height="52" viewBox="0 0 48 48" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round">
    <rect fill="currentColor" x="9" y="11" width="30" height="20" rx="3" />
    <path d="M4 36.5h40" />
  </svg>
);

/** The mark. `small` is the heavier drawing for sizes up to 32 px. */
export function Logo({ size, small = false }: { size: number; small?: boolean }) {
  return small ? (
    <svg aria-hidden width={size} height={size} viewBox="0 0 48 48" fill="none" stroke="currentColor">
      <path d="M27.5 16.4V16.5A11.5 11.5 0 0 0 4.5 16.5V31.5A11.5 11.5 0 0 0 27.5 31.5V31.6" strokeWidth="6.4" />
      <path d="M27 24C36 24 34.5 11.6 44.5 11.6M27 24C36 24 34.5 36.4 44.5 36.4M27 24H44.5" strokeWidth="4.8" strokeLinecap="round" />
      <path d="M16 24H29" strokeWidth="4.8" />
      <circle cx="16" cy="24" r="5.4" fill="currentColor" stroke="none" />
    </svg>
  ) : (
    <svg aria-hidden width={size} height={size} viewBox="0 0 48 48" fill="none" stroke="currentColor">
      <path d="M27.5 17.6V16.5A11.5 11.5 0 0 0 4.5 16.5V31.5A11.5 11.5 0 0 0 27.5 31.5V30.4" strokeWidth="5.6" />
      <path d="M27 24C36 24 34.5 12.5 44.5 12.5M27 24C36 24 34.5 35.5 44.5 35.5M27 24H44.5" strokeWidth="4" strokeLinecap="round" />
      <path d="M16 24H29" strokeWidth="4" />
      <circle cx="16" cy="24" r="4.8" fill="currentColor" stroke="none" />
    </svg>
  );
}
