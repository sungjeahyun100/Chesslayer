export function ManaIcon({ className }: { className?: string }) {
  return (
    <svg
      className={className ? `mana-icon ${className}` : "mana-icon"}
      viewBox="0 0 16 16"
      width="14"
      height="14"
      fill="none"
      aria-hidden="true"
    >
      <circle cx="8" cy="8" r="6.5" fill="#137ef2" stroke="#d8b566" strokeWidth="1.4" />
      <circle cx="7.4" cy="7.4" r="3.8" fill="#56cbff" fillOpacity="0.65" />
      <ellipse cx="5.9" cy="5.2" rx="1.9" ry="1.1" transform="rotate(-24 5.9 5.2)" fill="#e6f9ff" fillOpacity="0.88" />
    </svg>
  );
}
