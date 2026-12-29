import { useLanguage } from "../i18n/LanguageContext";

const GITHUB = "https://github.com/crhistian-cornejo/Bruh";

export function Footer() {
  const { t } = useLanguage();

  return (
    <footer className="border-t border-[var(--line)] px-4 py-12">
      <div className="wrap">
        <p className="display max-w-3xl text-4xl sm:text-5xl">{t.footer.fork}</p>

        <div className="mt-8 overflow-hidden rounded-[24px] bg-[#1b1730]">
          <img src="/formas.png" alt={t.footer.shapes} className="w-full" />
          <ul className="grid grid-cols-6 gap-1 px-2 pb-4 text-center text-[10px] text-white/60 sm:text-sm">
            {t.footer.shapeNames.map((name) => (
              <li key={name}>{name}</li>
            ))}
          </ul>
        </div>

        <div className="mt-10 flex flex-col items-start justify-between gap-6 md:flex-row md:items-center">
          <a href="#top" className="flex items-center gap-2 no-underline" aria-label="Bruh">
            <img src="/mascot-ink.svg" alt="" className="h-8 w-8" />
            <span className="font-[family-name:var(--font-display)] text-2xl font-bold tracking-[-0.04em]">Bruh</span>
          </a>
          <nav className="flex flex-wrap gap-x-5 gap-y-2 text-sm text-[var(--muted)]">
            <a href={`${GITHUB}/blob/main/docs/features.md`} target="_blank" rel="noreferrer">
              {t.footer.guide}
            </a>
            <a href={`${GITHUB}/blob/main/CHANGELOG.md`} target="_blank" rel="noreferrer">
              {t.footer.changelog}
            </a>
            <a href={`${GITHUB}/blob/main/SECURITY.md`} target="_blank" rel="noreferrer">
              {t.footer.security}
            </a>
            <a href={`${GITHUB}/blob/main/LICENSE`} target="_blank" rel="noreferrer">
              {t.footer.license}
            </a>
            <a href={GITHUB} target="_blank" rel="noreferrer">
              {t.footer.github}
            </a>
          </nav>
        </div>
        <p className="mt-8 max-w-3xl text-xs leading-relaxed text-[var(--muted)]">{t.footer.legal}</p>
      </div>
    </footer>
  );
}
