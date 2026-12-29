import { useLanguage } from "../i18n/LanguageContext";
import { WorkspaceMock } from "./WorkspaceMock";

const GITHUB = "https://github.com/crhistian-cornejo/Bruh";

export function Hero() {
  const { t } = useLanguage();

  return (
    <section id="top" className="hero">
      <div className="wrap relative z-10 px-5 pb-2 pt-8 md:px-0 md:pt-9">
        <div className="grid gap-8 lg:grid-cols-[1.15fr_0.85fr] lg:items-end">
          <div>
            <p className="kicker !text-white/55">{t.hero.kicker}</p>
            <h1 className="display mt-3 text-[3.1rem] text-[#f6f3ee] sm:text-[4.6rem]">
              <span className="block">{t.hero.titleA}</span>
              <span className="italic-line mt-1 block text-[#f6f3ee]">{t.hero.titleB}</span>
            </h1>
          </div>
          <div className="lg:pb-2">
            <p className="max-w-md text-lg leading-relaxed text-white/88">{t.hero.lead}</p>
            <p className="mt-3 max-w-md text-white/58">{t.hero.sub}</p>
            <div className="mt-6 flex flex-wrap gap-3">
              <a href="#download" className="btn btn-on-dark">
                {t.hero.download}
              </a>
              <a href={GITHUB} className="btn btn-ghost-dark" target="_blank" rel="noreferrer">
                {t.hero.github}
              </a>
            </div>
            <p className="mt-4 text-sm text-white/45">{t.hero.early}</p>
          </div>
        </div>

        <ul className="mt-6 flex flex-wrap gap-x-5 gap-y-2 text-sm text-white/50">
          {t.subs.items.map((item) => (
            <li key={item.name}>{item.name}</li>
          ))}
        </ul>
      </div>

      <div className="relative z-10 px-3 pb-10 pt-3 sm:px-6 sm:pb-12">
        <div className="relative mx-auto max-w-[1140px]">
          <WorkspaceMock />
          <img
            src="/mascot.svg"
            alt=""
            className="absolute -right-3 bottom-10 hidden h-[78px] w-[78px] drop-shadow-[0_16px_28px_rgba(0,0,0,0.45)] xl:block"
          />
        </div>
        <p className="relative z-10 mx-auto mt-5 w-fit text-center text-xs text-white/45">{t.mock.clinging}</p>
      </div>
    </section>
  );
}
