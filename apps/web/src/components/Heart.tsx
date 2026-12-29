export function Heart({
  from,
  to,
  id,
  className = "heart",
}: {
  from: string;
  to: string;
  id: string;
  className?: string;
}) {
  return (
    <svg className={className} viewBox="0 0 32 32" aria-hidden>
      <defs>
        <linearGradient id={id} x1="0.3" y1="0" x2="0.7" y2="1">
          <stop stopColor={from} />
          <stop offset="1" stopColor={to} />
        </linearGradient>
      </defs>
      <path
        d="M16 27.2C16 27.2 4.4 19.6 4.4 12.1 4.4 7.6 7.8 4.6 11.6 4.6c2.2 0 3.8 1.2 4.4 2.4.6-1.2 2.2-2.4 4.4-2.4 3.8 0 7.2 3 7.2 7.5 0 7.5-11.6 15.1-11.6 15.1Z"
        fill={`url(#${id})`}
      />
      <ellipse cx="12.2" cy="13.2" rx="1.35" ry="2.15" fill="#16171f" />
      <ellipse cx="19.8" cy="13.2" rx="1.35" ry="2.15" fill="#16171f" />
    </svg>
  );
}
