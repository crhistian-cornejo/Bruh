import { LanguageProvider } from "./i18n/LanguageContext";
import { Download } from "./components/Download";
import { Features } from "./components/Features";
import { Footer } from "./components/Footer";
import { Hero } from "./components/Hero";
import { HowItWorks } from "./components/HowItWorks";
import { Navbar } from "./components/Navbar";
import { Privacy } from "./components/Privacy";
import { Subscriptions } from "./components/Subscriptions";

export default function App() {
  return (
    <LanguageProvider>
      <div className="page-shell">
        <Navbar />
        <main>
          <Hero />
          <Subscriptions />
          <Features />
          <HowItWorks />
          <Privacy />
          <Download />
        </main>
        <Footer />
      </div>
    </LanguageProvider>
  );
}
