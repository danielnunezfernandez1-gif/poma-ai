import { lazy, Suspense } from "react";
import { GuardianModal } from "./components/GuardianModal";
import { Sidebar } from "./components/Sidebar";
import { ToastContainer } from "./components/ToastContainer";
import { TopBar } from "./components/TopBar";
import { AppProvider, useApp } from "./store/appStore";

// Lazy-loaded views keep initial JS parse and memory footprint minimal
const HomeView = lazy(() => import("./views/HomeView").then((m) => ({ default: m.HomeView })));
const ChatView = lazy(() => import("./views/ChatView").then((m) => ({ default: m.ChatView })));
const FilesView = lazy(() => import("./views/FilesView").then((m) => ({ default: m.FilesView })));
const VigilanceView = lazy(() => import("./views/VigilanceView").then((m) => ({ default: m.VigilanceView })));
const SystemView = lazy(() => import("./views/SystemView").then((m) => ({ default: m.SystemView })));
const OllamaView = lazy(() => import("./views/OllamaView").then((m) => ({ default: m.OllamaView })));
const OptimizerView = lazy(() => import("./views/OptimizerView").then((m) => ({ default: m.OptimizerView })));
const AutomationsView = lazy(() => import("./views/AutomationsView").then((m) => ({ default: m.AutomationsView })));
const HistoryView = lazy(() => import("./views/HistoryView").then((m) => ({ default: m.HistoryView })));
const VersionView = lazy(() => import("./views/VersionView").then((m) => ({ default: m.VersionView })));
const SettingsView = lazy(() => import("./views/SettingsView").then((m) => ({ default: m.SettingsView })));

function WorkspaceShell() {
  const { activeSection } = useApp();

  const renderView = () => {
    switch (activeSection) {
      case "home":
        return <HomeView />;
      case "chat":
        return <ChatView />;
      case "files":
        return <FilesView />;
      case "vigilance":
        return <VigilanceView />;
      case "system":
        return <SystemView />;
      case "ollama":
        return <OllamaView />;
      case "optimizer":
        return <OptimizerView />;
      case "automations":
        return <AutomationsView />;
      case "history":
        return <HistoryView />;
      case "version":
        return <VersionView />;
      case "settings":
        return <SettingsView />;
    }
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-obsidian-950 text-mist-100">
      <Sidebar />
      <div className="flex flex-1 min-w-0 flex-col">
        <TopBar />
        <main className="flex-1 overflow-y-auto px-6 py-5">
          <Suspense
            fallback={
              <div className="flex h-40 items-center justify-center text-xs text-mist-400">
                Cargando módulo...
              </div>
            }
          >
            {renderView()}
          </Suspense>
        </main>
      </div>
      <GuardianModal />
      <ToastContainer />
    </div>
  );
}

export function App() {
  return (
    <AppProvider>
      <WorkspaceShell />
    </AppProvider>
  );
}

export default App;
