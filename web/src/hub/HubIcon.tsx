const icons = {
  board: <>
    <rect x="3" y="3" width="18" height="18" rx="1.5" />
    <path fill="currentColor" stroke="none" d="M3 3h6v6H3zm12 0h6v6h-6zM9 9h6v6H9zm-6 6h6v6H3zm12 0h6v6h-6z" />
  </>,
  inventory: <>
    <path d="M3 9V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4v2M2 9h20v11H2zM3 12h6m6 0h6M7 3v6m10-6v6" />
    <rect x="9" y="10" width="6" height="5" rx="1" fill="currentColor" />
  </>,
  workshop: <>
    <path fill="currentColor" d="m12 12-8.2 9a1.45 1.45 0 0 1-2-2.1l9-8.1" />
    <path d="m7.5 7.5 4-4a6 6 0 0 1 6.9-1l-3.7 3.7 4 4 1.5-.5 2 2-4.8 4.8-2-2 .5-1.6-4-4-1.7 1.4z" />
  </>,
  draw: <>
    <circle cx="12" cy="8" r="6.75" />
    <path d="m7 13-2 8h14l-2-8M4.5 21.5h15M10 18h4" />
    <path d="M12 4.3 13.2 7l2.9 1-2.9 1.2-1.2 2.9-1.2-2.9L8 8l2.8-1Z" strokeWidth="1.1" fill="currentColor" />
  </>,
  codex: <>
    <path d="M12 6C9.4 4 6.6 3.6 2 4.2v14C6.5 17.5 9.1 18 12 20c2.9-2 5.5-2.5 10-1.8v-14C17.4 3.6 14.6 4 12 6Zm0 0v14M5.4 8.3q1.8-.1 3.5.6m-3.5 3q1.8-.1 3.5.6m6.3-3.6q1.8-.7 3.5-.6m-3.5 4.2q1.8-.7 3.5-.6" />
  </>,
  gear: <>
    <path d="M10 2h4l.7 2.6 1.5.6 2.3-1.4 2.8 2.8L20 9l.6 1.4 2.4.7v3.8l-2.4.7-.6 1.4 1.3 2.4-2.8 2.8-2.3-1.4-1.5.6L14 24h-4l-.7-2.6-1.5-.6-2.3 1.4-2.8-2.8L4 17l-.6-1.4L1 14.9v-3.8l2.4-.7L4 9 2.7 6.6l2.8-2.8 2.3 1.4 1.5-.6Z" transform="translate(1.2 .3) scale(.9)" />
    <circle cx="12" cy="12" r="3.5" />
  </>,
  trophy: <>
    <path d="M7 4h10v4c0 4-2 7-5 7s-5-3-5-7ZM7 6H2c0 4 2 6 6 6m9-6h5c0 4-2 6-6 6m-4 3v3m-4 3h8m-7 0 1-3h4l1 3" />
  </>,
  coin: <>
    <circle cx="12" cy="12" r="10.75" fill="#e8b955" stroke="#b48534" strokeWidth="1.2" />
    <circle cx="12" cy="12" r="8" stroke="#ffe49a" strokeWidth="1.4" />
    <path d="m12 5 4.2 7-4.2 7-4.2-7Z" fill="#fff2bc" stroke="#ab7629" strokeWidth="1" />
  </>,
  army: <>
    <circle cx="12" cy="7" r="3.5" />
    <path d="M6.5 20v-2a5.5 5.5 0 0 1 11 0v2Zm11-15a3 3 0 1 1 0 6m2 3c2 1 2.5 2.5 2.5 5h-2M6.5 5a3 3 0 1 0 0 6m-2 3C2.5 15 2 16.5 2 19h2" />
  </>,
  ascent: <path d="m2 19 7-13 7 13zm11-9 2.5-4L22 19h-3M6.2 12l2.3 1 1.5-1.5 2 1" />,
  arrow: <path d="M3 12h18m-7-7 7 7-7 7" />,
  chevron: <path d="m9 5 7 7-7 7" />,
  flag: <path d="M5 22V3m0 1q3-3 8-1t8 0v10q-3 2-8 0t-8 1" />,
  mouse: <>
    <rect x="5" y="2" width="14" height="20" rx="7" />
    <path d="M12 6v4" />
  </>,
  close: <path d="M6 6l12 12M6 18 18 6" />,
  lock: <>
    <rect x="5" y="10" width="14" height="11" rx="2" />
    <path d="M8 10V7a4 4 0 1 1 8 0v3m-4 4v3" />
  </>,
  search: <>
    <circle cx="10.5" cy="10.5" r="7" />
    <path d="m16 16 5 5" />
  </>,
  resume: <path d="M3 10a9 9 0 1 1 2 8M3 4v6h6m3-3v6l4 2" />,
  drop: <>
    <path d="M12 4v11m-5-5 5 5 5-5" />
    <path d="M5 19h14" />
  </>,
};

export function HubIcon({ name, size = 20 }: { name: keyof typeof icons; size?: number }) {
  return (
    <svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none"
      stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round">
      {icons[name]}
    </svg>
  );
}

export function HubBrand() {
  return (
    <div className="hub-brand">
      <svg aria-hidden="true" width="48" height="54" viewBox="0 0 48 54">
        <path fill="currentColor" d="M24 1 46 8v18q0 17-22 27Q2 43 2 26V8Z" />
        <path fill="none" stroke="#e7cb86" strokeWidth="1.4" d="M24 5 42 11v15q0 14-18 23Q6 40 6 26V11Z" />
        <path fill="#fffbea" d="m18 10 6 4c10 1 13 10 9 21H17q1-6 6-9l1-4-4 4-5 2-3-4 7-9Zm-1 27h15v2H16Z" />
        <circle cx="20" cy="19" r="1.2" fill="currentColor" />
      </svg>
      <div>CHESSLAYER<h1>원정 준비</h1></div>
    </div>
  );
}
