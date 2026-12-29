import type { ReactNode } from "react";
import { useLanguage } from "../i18n/LanguageContext";
import { Heart } from "./Heart";
import { Landscape } from "./Landscape";

export function Features() {
  const { t } = useLanguage();
  const items = t.features.items;

  return (
    <section id="features">
      <div className="section pb-4">
        <div className="wrap">
          <p className="kicker">{t.features.kicker}</p>
          <h2 className="display mt-4 max-w-3xl text-4xl sm:text-6xl">{t.features.title}</h2>
          <p className="mt-5 max-w-2xl text-[var(--muted)]">{t.features.lead}</p>
        </div>
      </div>

      <Scene kicker="01" title={items[1].title} body={items[1].body} visual={<DiffStage />} />
      <Scene kicker="02" title={items[3].title} body={items[3].body} visual={<ParallelAgents />} flip />
      <Scene kicker="03" title={items[2].title} body={items[2].body} visual={<CanvasStage />} />
      <Scene kicker="04" title={items[0].title} body={items[0].body} visual={<UsageStage />} flip />
      <Scene kicker="05" title={items[4].title} body={items[4].body} visual={<VoiceStage />} />
      <Scene kicker="06" title={items[5].title} body={items[5].body} visual={<ScreenStage />} flip />

      <div className="bg-[#0b0a0f] px-5 py-16 text-[#f3f0ea]">
        <div className="wrap grid items-center gap-10 md:grid-cols-[1.1fr_auto]">
          <div>
            <p className="kicker !text-white/55">{items[6].title}</p>
            <h3 className="display mt-4 max-w-2xl text-4xl sm:text-5xl">{items[6].title}</h3>
            <p className="mt-4 max-w-xl text-white/70">{items[6].body}</p>
          </div>
          <div className="flex items-center gap-5">
            <div className="relative h-40 w-40">
              <img src="/mascot.svg" alt="" className="h-full w-full" />
              <div className="wave absolute -right-1 bottom-4 flex h-8 items-end gap-1 text-white" aria-hidden>
                <span style={{ animationDelay: "0s" }} />
                <span style={{ animationDelay: "0.1s" }} />
                <span style={{ animationDelay: "0.2s" }} />
                <span style={{ animationDelay: "0.05s" }} />
              </div>
            </div>
            <div className="min-w-[180px] rounded-2xl border border-white/10 bg-white/5 px-4 py-3">
              <p className="text-[11px] uppercase tracking-[0.14em] text-white/45">{t.features.stage.playing}</p>
              <p className="mt-2 text-sm">{t.features.stage.track}</p>
              <p className="mt-1 text-[12px] text-white/50">Spotify</p>
            </div>
          </div>
        </div>
      </div>

      <Scene kicker="07" title={items[7].title} body={items[7].body} visual={<DevicesStage />} />
    </section>
  );
}

function Scene({
  kicker,
  title,
  body,
  visual,
  flip = false,
}: {
  kicker: string;
  title: string;
  body: string;
  visual: ReactNode;
  flip?: boolean;
}) {
  return (
    <div className="section border-t border-[var(--line)] py-14">
      <div className={`wrap grid items-center gap-10 lg:grid-cols-2 ${flip ? "lg:[&>*:first-child]:order-2" : ""}`}>
        <div>
          <p className="kicker">{kicker}</p>
          <h3 className="display mt-3 text-3xl sm:text-5xl">{title}</h3>
          <p className="mt-4 max-w-md text-[var(--muted)]">{body}</p>
        </div>
        <div>{visual}</div>
      </div>
    </div>
  );
}

function DiffStage() {
  const { t } = useLanguage();
  return (
    <div className="app-window">
      <div className="flex items-center justify-between border-b border-white/8 px-4 py-2.5 text-[12px] text-[var(--app-muted)]">
        <span>{t.mock.changes}</span>
        <span className="text-[#7dcea0]">{t.mock.plus}</span>
      </div>
      <div className="grid min-h-[300px] md:grid-cols-[140px_minmax(0,1fr)]">
        <div className="hidden border-r border-white/8 p-3 text-[12px] text-[var(--app-muted)] md:block">
          <p className="text-[#eceaf2]">src/Hero.tsx</p>
          <p className="mt-2">src/App.tsx</p>
          <p className="mt-2">index.css</p>
        </div>
        <div className="relative p-4">
          <Landscape />
          <div className="relative overflow-hidden rounded-xl border border-white/8 bg-[#12131a]/90 font-mono text-[12px]">
            <p className="border-b border-white/8 px-3 py-2 text-[var(--app-muted)]">src/Hero.tsx</p>
            <p className="bg-[#3a2428] px-3 py-2 text-[#f0b4b4]">− {t.mock.diffOld}</p>
            <p className="bg-[#1d3328] px-3 py-2 text-[#b7e4c7]">+ {t.mock.diffNew}</p>
            <p className="bg-[#1d3328] px-3 py-2 text-[#b7e4c7]">+ {t.mock.diffBtn}</p>
          </div>
          <div className="relative mt-4 flex items-center justify-between rounded-xl border border-white/8 bg-[#1c1d27] px-3 py-2 text-[12px]">
            <span className="text-[var(--app-muted)]">{t.mock.undoHint}</span>
            <span className="rounded-full bg-[#eceaf2] px-2.5 py-1 text-[#16171f]">{t.mock.undo}</span>
          </div>
        </div>
      </div>
    </div>
  );
}

function ParallelAgents() {
  const { t } = useLanguage();
  const rows = [
    { name: "reviewer", model: "Claude", line: t.features.stage.reviewLine, from: "#9ad7ff", to: "#4d7dff", id: "feat-reviewer" },
    { name: "covers", model: "GPT", line: t.features.stage.testsLine, from: "#ffd0a0", to: "#ff7a45", id: "feat-covers" },
    { name: "mail", model: "Gemini", line: t.features.stage.summaryLine, from: "#c8f5b8", to: "#3dbe72", id: "feat-mail" },
  ];

  return (
    <div className="app-window p-4">
      <p className="text-[11px] uppercase tracking-[0.14em] text-[var(--app-muted)]">{t.features.stage.parallel}</p>
      <div className="mt-3 grid gap-2">
        {rows.map((row) => (
          <article key={row.name} className="flex items-start gap-3 rounded-xl border border-white/8 bg-[#1c1d27] px-3 py-3">
            <Heart from={row.from} to={row.to} id={row.id} />
            <div className="min-w-0">
              <p className="text-[13px]">
                {row.name} <span className="text-[var(--app-muted)]">· {row.model}</span>
              </p>
              <p className="mt-1 text-[12px] text-[#d5d2dc]">
                {row.line}
                <span className="caret" />
              </p>
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}

function CanvasStage() {
  const { t } = useLanguage();
  return (
    <div className="app-window">
      <div className="flex items-center justify-between border-b border-white/8 px-4 py-2.5 text-[12px] text-[var(--app-muted)]">
        <span>{t.features.stage.canvas}</span>
        <span>{t.features.stage.page}</span>
      </div>
      <div className="relative min-h-[320px] px-4 pb-4 pt-8">
        <p className="text-center font-[family-name:var(--font-display)] text-3xl">{t.features.stage.what}</p>
        <div className="mx-auto mt-5 max-w-md rounded-2xl bg-[#f4f1eb] px-4 py-3 text-[13px] text-[#16171f]">
          {t.features.stage.cafePrompt}
        </div>
        <div className="mt-4 flex flex-wrap justify-center gap-2 text-[11px] text-[var(--app-muted)]">
          {t.features.stage.chips.map((chip) => (
            <span key={chip} className="chip">
              {chip}
            </span>
          ))}
        </div>
        <div className="mt-6 grid gap-3 sm:grid-cols-2">
          <div className="rounded-xl bg-[#f4f1eb] p-4 text-[#16171f]">
            <p className="text-[11px] text-[#6d6772]">{t.features.stage.cafe}</p>
            <p className="mt-3 font-[family-name:var(--font-display)] text-3xl leading-none">Nacar</p>
            <p className="mt-2 text-sm text-[#5c5662]">{t.features.stage.cafePrompt}</p>
            <div className="mt-5 h-8 w-28 rounded-full bg-[#16171f]" />
          </div>
          <div className="rounded-xl border border-white/8 bg-[#1c1d27] p-3 text-[12px] text-[var(--app-muted)]">
            <p>{t.features.stage.hover}</p>
            <div className="mt-3 space-y-2">
              <div className="h-8 rounded-lg bg-white/6" />
              <div className="h-8 rounded-lg bg-white/10" />
              <div className="h-8 rounded-lg bg-white/6" />
            </div>
            <p className="mt-4 font-mono text-[11px] text-[#d5d2dc]">HTML · TSX · Swift</p>
          </div>
        </div>
      </div>
    </div>
  );
}

function UsageStage() {
  const { t } = useLanguage();
  const bars = [
    { name: "Claude", value: "59%", width: "59%" },
    { name: "Codex", value: "63%", width: "63%" },
    { name: "Grok", value: "24%", width: "24%" },
  ];
  return (
    <div className="app-window p-4">
      <p className="text-[11px] uppercase tracking-[0.14em] text-[var(--app-muted)]">{t.features.stage.usage}</p>
      <div className="mt-4 space-y-4">
        {bars.map((bar) => (
          <div key={bar.name}>
            <div className="flex justify-between text-[12px]">
              <span>{bar.name}</span>
              <span className="text-[var(--app-muted)]">{bar.value}</span>
            </div>
            <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-white/8">
              <div className="h-full rounded-full bg-[#eceaf2]" style={{ width: bar.width }} />
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function VoiceStage() {
  const { t } = useLanguage();
  return (
    <div className="app-window flex min-h-[280px] flex-col items-center justify-center p-6 text-center">
      <div className="relative h-28 w-28">
        <img src="/mascot.svg" alt="" className="h-full w-full" />
        <div className="wave absolute left-[28%] top-[42%] flex h-6 items-end gap-0.5 text-[#16171f]" aria-hidden>
          <span style={{ animationDelay: "0s" }} />
          <span style={{ animationDelay: "0.1s" }} />
          <span style={{ animationDelay: "0.18s" }} />
        </div>
        <div className="wave absolute right-[26%] top-[42%] flex h-6 items-end gap-0.5 text-[#16171f]" aria-hidden>
          <span style={{ animationDelay: "0.08s" }} />
          <span style={{ animationDelay: "0.16s" }} />
          <span style={{ animationDelay: "0.04s" }} />
        </div>
      </div>
      <p className="mt-5 text-[13px] text-[var(--app-muted)]">{t.features.stage.voice}</p>
    </div>
  );
}

function ScreenStage() {
  const { t } = useLanguage();
  return (
    <div className="app-window relative min-h-[280px] overflow-hidden">
      <div className="flex items-center gap-2 border-b border-white/8 px-3 py-2">
        <div className="traffic" aria-hidden>
          <span className="bg-[#ff5f57]" />
          <span className="bg-[#febc2e]" />
          <span className="bg-[#28c840]" />
        </div>
        <p className="text-[12px] text-[var(--app-muted)]">{t.features.stage.settings}</p>
      </div>
      <div className="grid min-h-[230px] grid-cols-[120px_minmax(0,1fr)]">
        <div className="border-r border-white/8 p-3 text-[12px] text-[var(--app-muted)]">
          <p>General</p>
          <p className="mt-2">Fondo</p>
          <p className="mt-2 text-[#eceaf2]">{t.features.stage.export}</p>
        </div>
        <div className="relative p-4">
          <p className="text-[13px]">{t.features.stage.export}</p>
          <p className="mt-2 text-[12px] text-[var(--app-muted)]">PDF, PNG, SVG, HTML</p>
          <div className="mt-5 rounded-xl border border-white/8 bg-[#1c1d27] px-3 py-3 text-[12px]">HTML · TypeScript · Swift</div>
          <div className="absolute bottom-8 right-8 flex items-center gap-2">
            <span className="rounded-full bg-[#eceaf2] px-2 py-0.5 text-[11px] text-[#16171f]">{t.features.stage.here}</span>
            <span className="text-2xl leading-none">↖</span>
          </div>
        </div>
      </div>
    </div>
  );
}

function DevicesStage() {
  const { t } = useLanguage();
  return (
    <div className="grid items-end gap-4 sm:grid-cols-[1.25fr_0.75fr]">
      <div className="app-window relative min-h-[260px] overflow-hidden">
        <div className="flex items-center gap-2 border-b border-white/8 px-3 py-2">
          <div className="traffic" aria-hidden>
            <span className="bg-[#ff5f57]" />
            <span className="bg-[#febc2e]" />
            <span className="bg-[#28c840]" />
          </div>
          <p className="text-[12px] text-[var(--app-muted)]">{t.features.stage.desktop}</p>
        </div>
        <div className="relative min-h-[220px] p-4">
          <Landscape />
          <p className="relative font-[family-name:var(--font-display)] text-3xl">{t.mock.hello}</p>
          <p className="relative mt-2 text-[12px] text-[var(--app-muted)]">{t.mock.helloSub}</p>
          <div className="composer relative mt-16">
            <span className="min-w-0 flex-1 truncate">{t.mock.placeholder}</span>
            <span className="grid h-7 w-7 place-items-center rounded-full bg-[#eceaf2] text-[12px] text-[#16171f]">↑</span>
          </div>
        </div>
      </div>
      <div className="mx-auto w-[176px] rounded-[34px] border border-black/20 bg-[#111] p-2 shadow-[0_24px_50px_rgba(0,0,0,0.28)]">
        <div className="mx-auto h-3 w-14 rounded-full bg-white/15" />
        <div className="mt-3 min-h-[240px] rounded-[24px] bg-[#16171f] px-3 py-4 text-[#eceaf2]">
          <p className="text-center text-[10px] text-white/50">{t.features.stage.mobile}</p>
          <img src="/mascot.svg" alt="" className="mx-auto mt-8 h-14 w-14" />
          <p className="mt-4 text-center text-[12px]">{t.mock.thread}</p>
          <div className="mt-8 rounded-2xl bg-[#1c1d27] px-3 py-2 text-[11px] text-[var(--app-muted)]">{t.mock.placeholder}</div>
        </div>
      </div>
    </div>
  );
}
