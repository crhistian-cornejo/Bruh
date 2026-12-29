import { useLanguage } from "../i18n/LanguageContext";

export function Subscriptions() {
  const { t } = useLanguage();

  return (
    <section id="subscriptions" className="section">
      <div className="wrap">
        <div className="grid gap-8 lg:grid-cols-[0.9fr_1.1fr] lg:items-end">
          <div>
            <p className="kicker">{t.subs.kicker}</p>
            <h2 className="display mt-4 text-4xl sm:text-6xl">{t.subs.title}</h2>
          </div>
          <p className="max-w-md text-[var(--muted)] lg:justify-self-end">{t.subs.lead}</p>
        </div>

        <ul className="mt-10 border-t border-[var(--line)]">
          {t.subs.items.map((item) => (
            <li key={item.name} className="grid grid-cols-[1fr_auto] items-baseline gap-4 border-b border-[var(--line)] py-5 sm:grid-cols-[240px_1fr_auto]">
              <span className="font-[family-name:var(--font-display)] text-2xl sm:text-3xl">{item.name}</span>
              <span className="hidden text-sm text-[var(--muted)] sm:block">{item.note}</span>
              <code className="rounded-md bg-[var(--paper-2)] px-2 py-1 font-mono text-sm text-[var(--ink)]">{item.how}</code>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
