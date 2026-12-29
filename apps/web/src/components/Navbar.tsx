import { useState } from "react";
import { useLanguage } from "../i18n/LanguageContext";

const GITHUB = "https://github.com/crhistian-cornejo/Bruh";

export function Navbar() {
  const { lang, setLang, t } = useLanguage();
  const [open, setOpen] = useState(false);

  const links = [
    { href: "#subscriptions", label: t.nav.subs },
    { href: "#features", label: t.nav.features },
    { href: "#how-it-works", label: t.nav.how },
    { href: "#privacy", label: t.nav.privacy },
  ];

  return (
    <header className="sticky top-0 z-30 border-b border-white/10 bg-[#0b0a0f] text-[#f3f0ea]">
      <div className="wrap flex items-center justify-between gap-3 px-4 py-2.5 md:px-0">
        <a href="#top" className="flex min-w-0 items-center gap-2 no-underline" aria-label="Bruh">
          <img src="/mascot.svg" alt="" className="h-7 w-7" />
          <span className="font-[family-name:var(--font-display)] text-[1.35rem] font-bold tracking-[-0.04em]">Bruh</span>
        </a>

        <nav className="hidden items-center gap-6 text-sm text-white/65 lg:flex">
          {links.map((link) => (
            <a key={link.href} href={link.href} className="no-underline hover:text-white">
              {link.label}
            </a>
          ))}
        </nav>

        <div className="flex shrink-0 items-center gap-2">
          <div className="flex overflow-hidden rounded-full border border-white/15 text-xs font-semibold" role="group" aria-label="Language">
            <button
              type="button"
              className={`px-2.5 py-1 ${lang === "es" ? "bg-white text-[#0b0a0f]" : "text-white/60"}`}
              onClick={() => setLang("es")}
            >
              ES
            </button>
            <button
              type="button"
              className={`px-2.5 py-1 ${lang === "en" ? "bg-white text-[#0b0a0f]" : "text-white/60"}`}
              onClick={() => setLang("en")}
            >
              EN
            </button>
          </div>
          <a href={GITHUB} className="hidden px-2 py-2 text-sm text-white/70 no-underline md:inline-flex" target="_blank" rel="noreferrer">
            {t.nav.github}
          </a>
          <a href="#download" className="btn btn-light hidden !min-h-9 !px-3.5 text-sm sm:inline-flex">
            {t.nav.cta}
          </a>
          <button
            type="button"
            className="inline-flex h-9 w-9 items-center justify-center rounded-full border border-white/15 lg:hidden"
            aria-expanded={open}
            aria-label={open ? t.nav.close : t.nav.menu}
            onClick={() => setOpen((v) => !v)}
          >
            <span aria-hidden className="relative block h-3 w-4">
              <span className={`absolute left-0 h-px w-4 bg-white ${open ? "top-1.5 rotate-45" : "top-0.5"}`} />
              <span className={`absolute left-0 h-px w-4 bg-white ${open ? "top-1.5 -rotate-45" : "top-2.5"}`} />
            </span>
          </button>
        </div>
      </div>

      {open ? (
        <div className="border-t border-white/10 px-4 py-4 lg:hidden">
          <div className="flex flex-col gap-3 text-sm">
            {links.map((link) => (
              <a key={link.href} href={link.href} className="no-underline" onClick={() => setOpen(false)}>
                {link.label}
              </a>
            ))}
            <a href={GITHUB} target="_blank" rel="noreferrer" className="no-underline">
              {t.nav.github}
            </a>
            <a href="#download" className="btn btn-light" onClick={() => setOpen(false)}>
              {t.nav.cta}
            </a>
          </div>
        </div>
      ) : null}
    </header>
  );
}
