import { NavLink, Navigate, Route, Routes } from "react-router";
import { api } from "./api";
import { useLoad } from "./hooks";
import Counter from "./pages/Counter";
import Home from "./pages/Home";
import MeetingDetails from "./pages/MeetingDetails";
import Settings from "./pages/Settings";
import "./App.css";

/** Shown when stored data exists but could not be read; nothing can be changed until fixed. */
function StorageBanner() {
  const { data: problem } = useLoad(api.getStorageError);
  if (!problem) return null;
  return (
    <div className="banner" role="alert">
      <strong>Your saved data could not be loaded.</strong> Changes are disabled so the file is not
      overwritten.
      <pre>{problem}</pre>
    </div>
  );
}

export default function App() {
  return (
    <div className="app">
      <nav className="nav" aria-label="Main">
        <NavLink to="/" end>
          Home
        </NavLink>
        <NavLink to="/counter">Counter</NavLink>
        <NavLink to="/settings">Settings</NavLink>
      </nav>
      <StorageBanner />
      <main>
        <Routes>
          <Route path="/" element={<Home />} />
          <Route path="/counter" element={<Counter />} />
          <Route path="/settings" element={<Settings />} />
          <Route path="/meeting/:id" element={<MeetingDetails />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </main>
    </div>
  );
}
