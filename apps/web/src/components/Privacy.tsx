import { useLanguage } from "../i18n/LanguageContext";

export function Privacy() {
  const { t } = useLanguage();

  return (
    <section id="privacy" className="bg-[#0b0a0f] px-5 py-20 text-[#f3f0ea]">
      <div className="wrap grid gap-12 lg:grid-cols-[0.9fr_1.1fr]">
        <div>
          <p className="kicker !text-white/55">{t.privacy.kicker}</p>
          <h2 className="display mt-4 text-4xl sm:text-6xl">{t.privacy.title}</h2>
          <p className="mt-5 text-white/75">{t.privacy.lead}</p>
        </div>
        <div>
          {t.privacy.points.map((point) => (
            <article key={point.title} className="border-t border-white/12 py-5">
              <h3 className="text-lg font-semibold">{point.title}</h3>
              <p className="mt-2 text-sm leading-relaxed text-white/70">{point.body}</p>
            </article>
          ))}
        </div>
      </div>
      <div className="wrap mt-8 border-t border-white/12 pt-8">
        <h3 className="text-lg font-semibold">{t.privacy.caveatsTitle}</h3>
        <ul className="mt-4 grid gap-3 text-sm text-white/70 md:grid-cols-2">
          {t.privacy.caveats.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </div>
    </section>
  );
}
