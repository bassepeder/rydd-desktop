import type { JSX } from "@solidjs/web";

type P = { size?: number };

const svg = (size: number, children: JSX.Element, box = 20) => (
  <svg width={size} height={size} viewBox={`0 0 ${box} ${box}`} aria-hidden="true">
    {children}
  </svg>
);

export const InboxIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <>
      <rect x="2" y="2.5" width="16" height="15" rx="3.2" fill="#3c8df5" />
      <path d="M4.5 11h3.2l.9 1.8h2.8l.9-1.8h3.2v3a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1z" fill="#fff" />
      <rect x="4.5" y="5" width="11" height="4.2" rx="0.8" fill="#fff" opacity=".55" />
    </>,
  );

export const TodayIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <path
      d="M10 1.8l2.45 5.02 5.5.78-3.98 3.86.94 5.47L10 14.33l-4.91 2.6.94-5.47-3.98-3.86 5.5-.78z"
      fill="#f7c331"
      stroke="#eaa91a"
      stroke-width=".6"
      stroke-linejoin="round"
    />,
  );

export const UpcomingIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <>
      <rect x="2.5" y="3" width="15" height="14.5" rx="2.6" fill="#fff" stroke="#e6556f" stroke-width="1.3" />
      <path d="M3.15 7.6h13.7V5.6a2 2 0 0 0-2-2H5.15a2 2 0 0 0-2 2z" fill="#e6556f" />
      <g fill="#e6556f" opacity=".85">
        <rect x="5" y="9.5" width="2" height="1.7" rx=".4" />
        <rect x="9" y="9.5" width="2" height="1.7" rx=".4" />
        <rect x="13" y="9.5" width="2" height="1.7" rx=".4" />
        <rect x="5" y="13" width="2" height="1.7" rx=".4" />
        <rect x="9" y="13" width="2" height="1.7" rx=".4" />
      </g>
    </>,
  );

export const AnytimeIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <>
      <path d="M10 10.6l7.2 3.3L10 17.3 2.8 13.9z" fill="#2c8a74" />
      <path d="M10 7.4l7.2 3.3L10 14.1 2.8 10.7z" fill="#3fb497" />
      <path d="M10 4l7.2 3.3L10 10.7 2.8 7.3z" fill="#7fd6bd" />
    </>,
  );

export const SomedayIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <>
      <rect x="2.5" y="3.5" width="15" height="4" rx="1.2" fill="#d6c27d" />
      <path d="M3.6 7.5h12.8v7.6a1.6 1.6 0 0 1-1.6 1.6H5.2a1.6 1.6 0 0 1-1.6-1.6z" fill="#e8d9a2" />
      <rect x="7.5" y="9.4" width="5" height="1.6" rx=".8" fill="#b89f52" />
    </>,
  );

export const LogbookIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <>
      <rect x="3.5" y="2.5" width="13" height="15" rx="2" fill="#4fb35c" />
      <rect x="3.5" y="2.5" width="2.6" height="15" rx="1" fill="#3a9447" />
      <path d="M8.3 10.2l1.9 1.9 3.6-3.9" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
    </>,
  );

export const TrashIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <>
      <path d="M5 6.5h10l-.8 9.6a1.6 1.6 0 0 1-1.6 1.4H7.4a1.6 1.6 0 0 1-1.6-1.4z" fill="#a3a7ad" />
      <rect x="3.5" y="4" width="13" height="2" rx=".8" fill="#8b9097" />
      <rect x="8" y="2.5" width="4" height="2" rx=".6" fill="#8b9097" />
    </>,
  );

export const AreaIcon = (p: P) =>
  svg(
    p.size ?? 18,
    <g fill="none" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" opacity=".55">
      <path d="M10 2.8l6.4 3.3v7.8L10 17.2l-6.4-3.3V6.1z" />
      <path d="M3.6 6.1L10 9.4l6.4-3.3M10 9.4v7.8" />
    </g>,
  );

export function ProjectIcon(p: P & { progress: number; color?: string }) {
  const r = 4.4;
  const pie = () => {
    const angle = Math.min(p.progress, 0.999) * 2 * Math.PI;
    const large = angle > Math.PI ? 1 : 0;
    return `M10 10V${10 - r}A${r} ${r} 0 ${large} 1 ${10 + r * Math.sin(angle)} ${10 - r * Math.cos(angle)}z`;
  };
  return (
    <svg width={p.size ?? 16} height={p.size ?? 16} viewBox="0 0 20 20" aria-hidden="true">
      <g style={{ color: p.color ?? "currentColor", opacity: p.color ? 1 : 0.55 }}>
        <circle cx="10" cy="10" r="7.6" fill="none" stroke="currentColor" stroke-width="1.5" />
        {p.progress > 0 && <path d={pie()} fill="currentColor" />}
      </g>
    </svg>
  );
}

const line = (d: string, size: number, width = 1.4) =>
  svg(size, <path d={d} fill="none" stroke="currentColor" stroke-width={width} stroke-linecap="round" stroke-linejoin="round" />);

export const PlusIcon = (p: P) => line("M10 4v12M4 10h12", p.size ?? 16, 1.5);
export const IssueIcon = (p: P & { state: string; merge?: boolean }) => {
  const color = p.state === "open" ? "#1a7f37" : p.state === "merged" || !p.merge ? "#8250df" : "#cf222e";
  return svg(
    p.size ?? 13,
    <g fill="none" stroke={color} stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      {p.merge && p.state !== "merged" ? (
        <>
          <circle cx="6" cy="4.5" r="1.8" />
          <circle cx="6" cy="15.5" r="1.8" />
          <circle cx="14" cy="15.5" r="1.8" />
          <path d="M6 6.3v7.4M14 13.7V8.5c0-1.7-1.2-3-3-3H9.5M11 3.8L9.3 5.5 11 7.2" />
        </>
      ) : p.state === "merged" ? (
        <>
          <circle cx="6" cy="4.5" r="1.8" />
          <circle cx="6" cy="15.5" r="1.8" />
          <circle cx="14" cy="10" r="1.8" />
          <path d="M6 6.3v7.4M6.8 6c.8 2.6 3.2 4 5.4 4" />
        </>
      ) : (
        <>
          <circle cx="10" cy="10" r="7" />
          {p.state === "open" ? <circle cx="10" cy="10" r="1.4" fill={color} stroke="none" /> : <path d="M7 10.2l2 2 4-4.2" />}
        </>
      )}
    </g>,
  );
};
export const LaptopIcon = (p: P) => line("M5 5h10v7.5H5zM2.5 15.5h15", p.size ?? 14, 1.3);
export const MoonIcon = (p: P) =>
  svg(p.size ?? 14, <path d="M15.5 12.6A6.6 6.6 0 0 1 7.4 4.5a6.6 6.6 0 1 0 8.1 8.1z" fill="#6a8fd8" />);
export const FlagIcon = (p: P) => line("M5 17V3.5M5 4h8.5l-1.8 3.2L13.5 10.4H5", p.size ?? 14);
export const TagIcon = (p: P) =>
  svg(
    p.size ?? 14,
    <g fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round">
      <path d="M3 3.5h6.3l7.4 7.4-5.8 5.8-7.4-7.4z" />
      <circle cx="6.6" cy="7" r="1.1" fill="currentColor" stroke="none" />
    </g>,
  );
export const ChecklistIcon = (p: P) => line("M3.5 5.5l1.3 1.3 2.2-2.4M9.5 5.6h7M3.5 11.5l1.3 1.3 2.2-2.4M9.5 11.6h7", p.size ?? 14);
export const NotesIcon = (p: P) => line("M5 3h7l3 3v11H5zM12 3v3h3M7.5 10h5M7.5 13h5", p.size ?? 12, 1.3);
export const RepeatIcon = (p: P) =>
  svg(
    p.size ?? 14,
    <path
      d="M16.5 3.5l3 3-3 3M19.5 6.5h-11A4.5 4.5 0 0 0 4 11v.5M7.5 20.5l-3-3 3-3M4.5 17.5h11a4.5 4.5 0 0 0 4.5-4.5v-.5"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
    />,
    24,
  );
export const CalendarIcon = (p: P) => line("M3.5 5.5h13v11h-13zM3.5 8.5h13M7 3.5v3M13 3.5v3", p.size ?? 16);
export const ArrowIcon = (p: P) => line("M4 10h12M11.5 5.5L16 10l-4.5 4.5", p.size ?? 16);
export const SearchIcon = (p: P) => line("M8.8 14.6a5.8 5.8 0 1 0 0-11.6 5.8 5.8 0 0 0 0 11.6zM13 13l4 4", p.size ?? 16);
export const HeadingIcon = (p: P) => line("M3.5 6h13M3.5 10h8M3.5 14h8M14 12v5M11.5 14.5h5", p.size ?? 16);
export const MoreIcon = (p: P) =>
  svg(
    p.size ?? 16,
    <g fill="currentColor">
      <circle cx="4.5" cy="10" r="1.4" />
      <circle cx="10" cy="10" r="1.4" />
      <circle cx="15.5" cy="10" r="1.4" />
    </g>,
  );
export const SlidersIcon = (p: P) => line("M3.5 6h13M3.5 14h13M7 4v4M13 12v4", p.size ?? 16);
export const ChevronIcon = (p: P) => line("M7.5 5l5 5-5 5", p.size ?? 12, 1.6);
