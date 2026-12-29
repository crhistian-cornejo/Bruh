import { useState } from "react";
import { useLanguage } from "../i18n/LanguageContext";
import { Heart } from "./Heart";
import { Landscape } from "./Landscape";

type Pane = "diffs" | "canvas" | "terminal" | "sim";

const AGENTS = [
  { name: "reviewer", from: "#9ad7ff", to: "#4d7dff", id: "heart-reviewer" },
  { name: "covers", from: "#ffd0a0", to: "#ff7a45", id: "heart-covers" },
  { name: "mail", from: "#c8f5b8", to: "#3dbe72", id: "heart-mail" },
] as const;

export function WorkspaceMock() {
  const { t } = useLanguage();
  const [pane, setPane] = useState<Pane>("diffs");
  const [undone, setUndone] = useState(false);

  const panes: { id: Pane; label: string; hint: string }[] = [
    { id: "diffs", label: t.mock.changes, hint: "D" },
    { id: "terminal", label: t.mock.terminal, hint: "J" },
    { id: "canvas", label: t.mock.canvas, hint: "L" },
    { id: "sim", label: t.mock.simulator, hint: "" },
  ];

  return (
    <div className="app-window">
      <div className="flex items-center gap-3 border-b border-white/8 px-3 py-2">
        <div className="traffic" aria-hidden>
          <span className="bg-[#ff5f57]" />
          <span className="bg-[#febc2e]" />
          <span className="bg-[#28c840]" />
        </div>
        <div className="hidden items-center gap-2.5 text-[var(--app-muted)] sm:flex" aria-hidden>
          <span className="text-[13px]">⌕</span>
          <span className="text-[13px]">✎</span>
          <span className="text-[13px]">▭</span>
        </div>
        <p className="min-w-0 flex-1 truncate text-center text-[12px] text-[#d5d2dc]">{t.mock.thread}</p>
        <div className="hidden items-center gap-2 text-[11px] text-[var(--app-muted)] md:flex" aria-hidden>
          <span>+</span>
          <span>▣</span>
          <span>{t.mock.canvas}</span>
        </div>
      </div>

      <div className="grid lg:grid-cols-[220px_minmax(0,1fr)_280px]">
        <aside className="hidden border-r border-white/8 bg-[#0d0e14] px-3 py-3 lg:flex lg:flex-col">
          <p className="flex items-center gap-2 px-1 py-1 text-[12px] text-[#d5d2dc]">
            <span aria-hidden>▤</span>
            {t.mock.inbox}
          </p>

          <div className="mt-4 flex items-center justify-between px-1 text-[12px] text-[#d5d2dc]">
            <span>{t.mock.agents}</span>
            <span className="text-[var(--app-muted)]">+ ···</span>
          </div>
          <div className="mt-2 grid gap-1">
            {AGENTS.map((agent) => (
              <div key={agent.name} className="flex items-center gap-2 rounded-lg px-1.5 py-1">
                <Heart from={agent.from} to={agent.to} id={agent.id} className="h-5 w-5" />
                <span className="truncate text-[12px] text-[#d5d2dc]">{agent.name}</span>
              </div>
            ))}
          </div>

          <div className="mt-4 flex items-center justify-between px-1 text-[12px] text-[#d5d2dc]">
            <span>{t.mock.canvases}</span>
            <span className="text-[var(--app-muted)]">+ ···</span>
          </div>
          <p className="mt-1 px-1.5 py-1 text-[12px] text-[var(--app-muted)]">{t.mock.canvasItem}</p>

          <div className="mt-3 flex items-center justify-between px-1 text-[12px] text-[#d5d2dc]">
            <span>{t.mock.threads}</span>
            <span className="text-[var(--app-muted)]">✎ ···</span>
          </div>
          <div className="mt-1 rounded-lg bg-white/8 px-2.5 py-2">
            <div className="flex items-center justify-between gap-2">
              <p className="truncate text-[12px]">{t.mock.thread}</p>
              <span className="text-[10px] text-[var(--app-muted)]">{t.mock.now}</span>
            </div>
            <p className="mt-0.5 text-[10px] text-[var(--app-muted)]">Claude</p>
          </div>

          <p className="mt-auto px-1 pt-6 text-[12px] text-[var(--app-muted)]">{t.mock.archived}</p>
          <div className="mt-3 flex items-center justify-between border-t border-white/8 px-1 pt-3">
            <img src="/mascot.svg" alt="" className="h-6 w-6" />
            <span className="text-[11px] text-[var(--app-muted)]">⌥⌘B</span>
          </div>
        </aside>

        <div className="relative flex min-h-[400px] min-w-0 flex-col bg-[#101118] lg:min-h-[500px]">
          <Landscape />
          <div className="relative flex flex-1 flex-col px-4 pb-3 pt-5 sm:px-6">
            <div className="ml-auto max-w-[78%] rounded-2xl bg-[#2a2c38] px-3.5 py-2.5 text-[13px] leading-relaxed text-[#f2f0f6]">
              {t.mock.you}
            </div>

            <div className="mt-5 max-w-[92%]">
              <div className="flex items-center gap-2 text-[12px] text-[var(--app-muted)]">
                <img src="/mascot.svg" alt="" className="h-4 w-4" />
                <span>Claude Sonnet</span>
              </div>
              <p className="mt-2 text-[13px] leading-relaxed text-[#e7e4ee]">{t.mock.bruh}</p>
            </div>

            <div className="relative mt-auto pt-20">
              <div className="mb-2 flex items-center gap-2 rounded-xl border border-white/8 bg-[#171821]/95 px-2.5 py-1.5 text-[11px] text-[var(--app-muted)]">
                <span className="text-[#d5d2dc]">Bruh</span>
                <span className="truncate">{t.mock.branch}</span>
                <span>{t.mock.worktree}</span>
                <span className="hidden sm:inline">{t.mock.fileCount}</span>
                <span className="ml-auto text-[#7dcea0]">{t.mock.plus}</span>
              </div>
              <div className="composer">
                <span className="min-w-0 flex-1 truncate">{t.mock.placeholder}</span>
                <span className="text-[15px] leading-none text-[#d5d2dc]">+</span>
                <span className="text-[13px] text-[#d5d2dc]" aria-hidden>
                  ✦
                </span>
                <span className="hidden items-center gap-1 text-[11px] sm:inline-flex">
                  <span className="h-1.5 w-1.5 rounded-full bg-[#7d8cff]" />
                  {t.mock.auto}
                </span>
                <span aria-hidden className="text-[13px]">
                  ◉
                </span>
                <span className="wave flex h-4 items-end gap-0.5 text-[#d5d2dc]" aria-hidden>
                  <span style={{ animationDelay: "0s" }} />
                  <span style={{ animationDelay: "0.12s" }} />
                  <span style={{ animationDelay: "0.24s" }} />
                </span>
                <span className="grid h-7 w-7 place-items-center rounded-full bg-[#eceaf2] text-[12px] text-[#16171f]">↑</span>
              </div>
            </div>
          </div>
        </div>

        <aside className="hidden border-l border-white/8 bg-[#12131a] lg:flex lg:flex-col">
          <div className="border-b border-white/8 p-2">
            {panes.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => setPane(item.id)}
                className={`flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-[12px] ${
                  pane === item.id ? "bg-white/10 text-white" : "text-[var(--app-muted)]"
                }`}
              >
                <span>{item.label}</span>
                <span className="text-[10px]">{item.hint}</span>
              </button>
            ))}
          </div>
          <div className="flex-1 p-3">
            {pane === "diffs" ? (
              <div>
                <div className="flex items-center justify-between text-[11px] text-[var(--app-muted)]">
                  <span>src/Hero.tsx</span>
                  <button
                    type="button"
                    onClick={() => setUndone((value) => !value)}
                    className="rounded-full border border-white/12 px-2 py-0.5 text-[11px] text-[#eceaf2]"
                  >
                    {undone ? t.mock.undone : t.mock.undo}
                  </button>
                </div>
                <div className="mt-3 overflow-hidden rounded-lg border border-white/8 font-mono text-[11px]">
                  <p className={`px-2.5 py-1.5 ${undone ? "text-[var(--app-muted)] line-through" : "bg-[#3a2428] text-[#f0b4b4]"}`}>
                    − {t.mock.diffOld}
                  </p>
                  <p className={`px-2.5 py-1.5 ${undone ? "bg-white/4 text-[var(--app-muted)]" : "bg-[#1d3328] text-[#b7e4c7]"}`}>
                    + {undone ? t.mock.diffOld : t.mock.diffNew}
                  </p>
                  <p className={`px-2.5 py-1.5 ${undone ? "text-[var(--app-muted)]" : "bg-[#1d3328] text-[#b7e4c7]"}`}>
                    + {t.mock.diffBtn}
                  </p>
                </div>
                <p className="mt-3 text-[11px] leading-relaxed text-[var(--app-muted)]">{t.mock.undoHint}</p>
              </div>
            ) : null}
            {pane === "canvas" ? (
              <div className="rounded-xl border border-white/8 bg-[#1b1c26] p-3">
                <p className="text-[11px] text-[var(--app-muted)]">{t.mock.canvasKind}</p>
                <p className="mt-6 text-center font-[family-name:var(--font-display)] text-2xl leading-none">{t.features.stage.what}</p>
                <p className="mt-4 rounded-2xl bg-[#f4f1eb] px-3 py-2 text-[12px] text-[#16171f]">{t.features.stage.cafePrompt}</p>
              </div>
            ) : null}
            {pane === "terminal" ? (
              <pre className="font-mono text-[11px] leading-6 text-[#c9c6d2]">
                {`~/atelier-web
$ cargo test
   Compiling bruh
    Finished
test result: ok`}
              </pre>
            ) : null}
            {pane === "sim" ? (
              <div className="mx-auto w-[148px] rounded-[28px] border border-white/15 bg-black p-2">
                <div className="mx-auto h-3 w-12 rounded-full bg-white/15" />
                <div className="mt-3 rounded-[18px] bg-[#f4f1eb] px-2 py-4 text-[#16171f]">
                  <p className="text-center text-[10px]">{t.mock.simulator}</p>
                  <p className="mt-6 text-center font-[family-name:var(--font-display)] text-lg">{t.features.stage.cafe}</p>
                  <div className="mx-auto mt-4 h-7 w-20 rounded-full bg-[#16171f]" />
                </div>
              </div>
            ) : null}
          </div>
        </aside>
      </div>
    </div>
  );
}
