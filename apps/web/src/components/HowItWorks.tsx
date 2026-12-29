import { useState } from "react";
import { useLanguage } from "../i18n/LanguageContext";

export function HowItWorks() {
  const { t } = useLanguage();
  const [mode, setMode] = useState<(typeof t.how.modes)[number]["id"]>("auto");
  const active = t.how.modes.find((item) => item.id === mode) ?? t.how.modes[0];

  return (
    <section id="how-it-works" className="section bg-[var(--paper-2)]">
      <div className="wrap">
        <p className="kicker">{t.how.kicker}</p>
        <h2 className="display mt-4 max-w-3xl text-4xl sm:text-6xl">{t.how.title}</h2>
        <p className="mt-4 max-w-2xl text-[var(--muted)]">{t.how.lead}</p>

        <div className="mt-8 flex flex-wrap gap-2">
          {t.how.modes.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setMode(item.id)}
              className={`rounded-full border px-4 py-2 text-sm ${
                mode === item.id ? "border-[var(--ink)] bg-[var(--ink)] text-[var(--paper)]" : "border-[var(--line)] text-[var(--muted)]"
              }`}
            >
              {item.name}
            </button>
          ))}
        </div>

        <div className="mt-6 grid gap-5 lg:grid-cols-[1fr_0.9fr]">
          <div className="rounded-2xl border border-[var(--line)] bg-[var(--paper)] p-6">
            <p className="kicker">{active.tag}</p>
            <h3 className="mt-3 font-[family-name:var(--font-display)] text-3xl">{active.name}</h3>
            <p className="mt-2 max-w-2xl text-[var(--muted)]">{active.body}</p>
          </div>
          <div className="app-window p-5">
            <p className="text-[11px] text-[var(--app-muted)]">{t.how.permitKicker}</p>
            <p className="mt-4 text-lg font-medium">{t.how.permitTitle}</p>
            <p className="mt-2 text-sm text-[var(--app-muted)]">{active.permit}</p>
            <div className="mt-6 flex gap-2">
              <span className="rounded-full bg-[#eceaf2] px-3 py-1.5 text-sm text-[#16171f]">{t.how.allow}</span>
              <span className="rounded-full border border-white/12 px-3 py-1.5 text-sm">{t.how.deny}</span>
            </div>
          </div>
        </div>

        <h3 className="kicker mt-14">{t.how.stepsTitle}</h3>
        <div className="mt-5 grid gap-8 md:grid-cols-2 xl:grid-cols-4">
          {t.how.steps.map((step) => (
            <article key={step.n} className="border-t border-[var(--line)] pt-4">
              <p className="font-[family-name:var(--font-display)] text-2xl">{step.n}</p>
              <h4 className="mt-3 text-lg font-semibold">{step.title}</h4>
              <p className="mt-2 text-sm leading-relaxed text-[var(--muted)]">{step.body}</p>
            </article>
          ))}
        </div>
      </div>
    </section>
  );
}
