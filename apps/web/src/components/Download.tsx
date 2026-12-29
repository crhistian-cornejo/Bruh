import { useState } from "react";
import { useLanguage } from "../i18n/LanguageContext";

const GITHUB = "https://github.com/crhistian-cornejo/Bruh";
const ACTIONS = "https://github.com/crhistian-cornejo/Bruh/actions";
const COMMANDS = `git clone https://github.com/crhistian-cornejo/Bruh.git
cd Bruh
scripts/build.sh            # macOS
.\\scripts\\build.ps1     # Windows`;

type Tab = "mac" | "win" | "source";

export function Download() {
  const { t } = useLanguage();
  const [tab, setTab] = useState<Tab>("mac");
  const [copied, setCopied] = useState(false);

  const copyClone = async () => {
    try {
      await navigator.clipboard.writeText(COMMANDS);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  };

  const cards: { id: Tab; label: string; detail: string }[] = [
    { id: "mac", label: t.download.mac, detail: t.download.macTitle },
    { id: "win", label: t.download.win, detail: t.download.winTitle },
    { id: "source", label: t.download.source, detail: t.download.sourceTitle },
  ];

  return (
    <section id="download" className="section">
      <div className="wrap">
        <p className="kicker">{t.download.kicker}</p>
        <h2 className="display mt-4 max-w-3xl text-4xl sm:text-6xl">{t.download.title}</h2>
        <p className="mt-4 max-w-2xl text-[var(--muted)]">{t.download.lead}</p>
        <p className="mt-3 max-w-2xl text-sm">{t.download.note}</p>

        <div className="mt-8 grid gap-3 sm:grid-cols-3">
          {cards.map((card) => (
            <button
              key={card.id}
              type="button"
              onClick={() => setTab(card.id)}
              className={`rounded-2xl border px-4 py-4 text-left ${
                tab === card.id ? "border-[var(--ink)] bg-[var(--ink)] text-[var(--paper)]" : "border-[var(--line)]"
              }`}
            >
              <span className="block text-lg font-semibold">{card.label}</span>
              <span className={`mt-1 block text-sm ${tab === card.id ? "text-white/70" : "text-[var(--muted)]"}`}>
                {card.detail}
              </span>
            </button>
          ))}
        </div>

        <div className="mt-5 rounded-2xl border border-[var(--line)] bg-white/40 p-6">
          {tab === "mac" ? (
            <>
              <h3 className="font-[family-name:var(--font-display)] text-3xl">{t.download.macTitle}</h3>
              <p className="mt-3 max-w-2xl text-[var(--muted)]">{t.download.macBody}</p>
              <p className="mt-3 text-sm">{t.download.macStep}</p>
            </>
          ) : null}
          {tab === "win" ? (
            <>
              <h3 className="font-[family-name:var(--font-display)] text-3xl">{t.download.winTitle}</h3>
              <p className="mt-3 max-w-2xl text-[var(--muted)]">{t.download.winBody}</p>
              <p className="mt-3 text-sm">{t.download.winStep}</p>
            </>
          ) : null}
          {tab === "source" ? (
            <>
              <h3 className="font-[family-name:var(--font-display)] text-3xl">{t.download.sourceTitle}</h3>
              <p className="mt-3 max-w-2xl text-[var(--muted)]">{t.download.sourceBody}</p>
              <div className="mt-4 overflow-hidden rounded-xl bg-[#121016] text-[#f3f0ea]">
                <div className="flex items-center justify-between border-b border-white/10 px-4 py-2 text-xs text-white/55">
                  <span>{t.download.clone}</span>
                  <button type="button" onClick={copyClone} className="text-white">
                    {copied ? t.download.copied : t.download.copy}
                  </button>
                </div>
                <pre className="overflow-x-auto p-4 font-mono text-xs leading-6">{COMMANDS}</pre>
              </div>
            </>
          ) : null}

          <div className="mt-6 flex flex-wrap gap-3">
            <a href={GITHUB} className="btn btn-primary" target="_blank" rel="noreferrer">
              {t.download.github}
            </a>
            <a href={ACTIONS} className="btn btn-ghost" target="_blank" rel="noreferrer">
              {t.download.actions}
            </a>
          </div>
        </div>
      </div>
    </section>
  );
}
