import React, { useState } from "react";
import { Check, Copy, Download, Layers, Plus, Trash2, X } from "lucide-react";
import { api } from "../lib/tauri";
import type { BootstrapResponse, CatalogItem } from "../types";
import type { Translation } from "../i18n/tr";

interface ProfilesViewProps {
  t: Translation;
  boot: BootstrapResponse;
  catalog?: CatalogItem[];
  onCreateProfile: (name: string, cloneActive: boolean) => void;
  onSwitchProfile: (id: string) => void;
  onDeleteProfile: (id: string) => void;
  onImportCode: (code: string) => void;
  onOpenMod?: (modId: string) => void;
  onToast: (msg: string) => void;
}

export const ProfilesView: React.FC<ProfilesViewProps> = ({
  t,
  boot,
  catalog = [],
  onCreateProfile,
  onSwitchProfile,
  onDeleteProfile,
  onImportCode,
  onOpenMod,
  onToast,
}) => {
  const [selectedId, setSelectedId] = useState(boot.state.activeProfileId);
  const [drawer, setDrawer] = useState<"none" | "create" | "import">("none");
  const [newName, setNewName] = useState("");
  const [cloneActive, setCloneActive] = useState(true);
  const [importText, setImportText] = useState("");

  const inspected =
    boot.state.profiles.find((p) => p.id === selectedId) ??
    boot.state.profiles.find((p) => p.id === boot.state.activeProfileId) ??
    boot.state.profiles[0];

  const handleExport = async (id: string) => {
    try {
      const code = await api.exportProfile(id);
      await navigator.clipboard.writeText(code);
      onToast(t.profiles.copiedToast);
    } catch (e) {
      onToast(String(e));
    }
  };

  if (!inspected) return null;
  const inspectedActive = inspected.id === boot.state.activeProfileId;

  return (
    <div className="h-full flex min-h-0">
      {/* Left Steam Collections Rail */}
      <aside className="w-[280px] shrink-0 bg-[var(--bg-rail)] border-r border-white/[0.06] flex flex-col min-h-0">
        <div className="p-4 border-b border-white/[0.06] space-y-3">
          <div className="flex items-center justify-between">
            <span className="font-label text-[11px] font-extrabold tracking-[0.16em] uppercase text-[var(--accent)]">
              {t.profiles.title}
            </span>
            <div className="flex items-center gap-1.5">
              <button
                onClick={() => setDrawer(drawer === "create" ? "none" : "create")}
                className={`px-2.5 py-1 rounded-full text-[11px] font-semibold flex items-center gap-1 transition cursor-pointer ${
                  drawer === "create"
                    ? "bg-[var(--accent)] text-white"
                    : "bg-white/[0.05] hover:bg-white/[0.10] text-[var(--text-secondary)]"
                }`}
              >
                <Plus className="w-3 h-3" /> {t.profiles.newBtn}
              </button>
              <button
                onClick={() => setDrawer(drawer === "import" ? "none" : "import")}
                className={`px-2.5 py-1 rounded-full text-[11px] font-semibold flex items-center gap-1 transition cursor-pointer ${
                  drawer === "import"
                    ? "bg-[var(--accent)] text-white"
                    : "bg-white/[0.05] hover:bg-white/[0.10] text-[var(--text-secondary)]"
                }`}
              >
                <Download className="w-3 h-3" /> {t.profiles.importShort}
              </button>
            </div>
          </div>

          {drawer === "create" && (
            <div className="pt-2 space-y-2.5 border-t border-white/[0.06]">
              <div className="flex items-center justify-between text-[11px] font-bold text-white">
                <span>{t.profiles.create}</span>
                <button onClick={() => setDrawer("none")} className="text-[var(--text-muted)] hover:text-white cursor-pointer">
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
              <input
                type="text"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder={t.profiles.namePlaceholder}
                className="w-full px-3 py-2 rounded-xl text-xs bg-white/[0.04] border border-white/10 outline-none focus:border-[var(--accent)]"
              />
              <button
                type="button"
                onClick={() => setCloneActive(!cloneActive)}
                className="w-full flex items-center justify-between text-[11px] text-[var(--text-secondary)] cursor-pointer py-1"
              >
                <span>{t.profiles.cloneActive}</span>
                <span
                  className={`w-8 h-4.5 rounded-full p-0.5 flex items-center transition ${
                    cloneActive ? "bg-[var(--accent)] justify-end" : "bg-white/15 justify-start"
                  }`}
                >
                  <span className="w-3.5 h-3.5 rounded-full bg-white shadow" />
                </span>
              </button>
              <button
                onClick={() => {
                  if (!newName.trim()) return;
                  onCreateProfile(newName.trim(), cloneActive);
                  setNewName("");
                  setDrawer("none");
                }}
                className="fmredux-launch-btn w-full py-2 rounded-full text-white text-xs font-bold cursor-pointer"
              >
                {t.profiles.createBtn}
              </button>
            </div>
          )}

          {drawer === "import" && (
            <div className="pt-2 space-y-2.5 border-t border-white/[0.06]">
              <div className="flex items-center justify-between text-[11px] font-bold text-white">
                <span>{t.profiles.importBtn}</span>
                <button onClick={() => setDrawer("none")} className="text-[var(--text-muted)] hover:text-white cursor-pointer">
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
              <input
                type="text"
                value={importText}
                onChange={(e) => setImportText(e.target.value)}
                placeholder="FMREDUX-PROF:..."
                className="w-full px-3 py-2 rounded-xl text-xs bg-white/[0.04] border border-white/10 outline-none focus:border-[var(--accent)]"
              />
              <button
                onClick={() => {
                  if (!importText.trim()) return;
                  onImportCode(importText.trim());
                  setImportText("");
                  setDrawer("none");
                }}
                className="fmredux-launch-btn w-full py-2 rounded-full text-white text-xs font-bold cursor-pointer"
              >
                {t.profiles.addBtn}
              </button>
            </div>
          )}
        </div>

        <div className="flex-1 overflow-y-auto p-2.5 space-y-1">
          {boot.state.profiles.map((p) => {
            const active = p.id === boot.state.activeProfileId;
            const selected = p.id === inspected.id;
            return (
              <button
                key={p.id}
                onClick={() => setSelectedId(p.id)}
                className={`w-full flex items-center justify-between gap-2 px-3 py-2.5 rounded-xl text-left transition cursor-pointer ${
                  selected
                    ? "bg-white/[0.08] text-white font-semibold"
                    : "text-[var(--text-secondary)] hover:bg-white/[0.04]"
                }`}
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  <span
                    className={`w-2 h-2 rounded-full shrink-0 ${
                      active ? "bg-emerald-400" : "bg-white/20"
                    }`}
                  />
                  <span className="text-xs truncate">{p.name}</span>
                </div>
                <span className="text-[11px] text-[var(--text-muted)] shrink-0">
                  {p.enabledMods.length}
                </span>
              </button>
            );
          })}
        </div>
      </aside>

      {/* Right Steam Collection Detail Canvas */}
      <main className="flex-1 overflow-y-auto bg-[var(--bg-page)] stadium-ambient px-9 py-8">
        <div className="max-w-5xl space-y-7 pb-12">
          <div className="pb-5 border-b border-white/[0.07] flex flex-wrap items-center justify-between gap-4">
            <div className="space-y-1">
              <div className="flex items-center gap-3">
                <h1 className="font-display font-black text-2xl text-white">{inspected.name}</h1>
                {inspectedActive && (
                  <span className="px-3 py-0.5 rounded-full text-[10px] font-label font-extrabold uppercase tracking-wider bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                    {t.profiles.activeBadge}
                  </span>
                )}
              </div>
              <p className="text-xs text-[var(--text-muted)]">{t.profiles.subtitle}</p>
            </div>

            <div className="flex items-center gap-2">
              {!inspectedActive && (
                <button
                  onClick={() => onSwitchProfile(inspected.id)}
                  className="fmredux-launch-btn px-5 py-2 rounded-full text-white text-xs font-display font-bold flex items-center gap-1.5 cursor-pointer"
                >
                  <Check className="w-4 h-4" /> {t.profiles.activate}
                </button>
              )}
              <button
                onClick={() => handleExport(inspected.id)}
                className="px-4 py-2 rounded-full bg-white/[0.05] hover:bg-white/[0.10] border border-white/[0.08] text-xs font-semibold flex items-center gap-1.5 transition cursor-pointer"
              >
                <Copy className="w-3.5 h-3.5" /> {t.profiles.exportBtn}
              </button>
              {!inspectedActive && boot.state.profiles.length > 1 && (
                <button
                  onClick={() => onDeleteProfile(inspected.id)}
                  title={t.profiles.deleteBtn}
                  className="p-2 rounded-full bg-white/[0.05] hover:bg-red-500/20 hover:text-red-400 border border-white/[0.08] text-[var(--text-muted)] transition cursor-pointer"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              )}
            </div>
          </div>

          <section className="space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="font-label text-xs font-extrabold uppercase tracking-[0.16em] text-[var(--accent)]">
                {t.profiles.modsInProfile(inspected.enabledMods.length)}
              </h2>
            </div>

            {inspected.enabledMods.length === 0 ? (
              <div className="py-14 border-t border-white/[0.05] flex flex-col items-center text-center space-y-3">
                <div className="w-12 h-12 rounded-2xl bg-white/[0.04] flex items-center justify-center text-[var(--text-muted)]">
                  <Layers className="w-6 h-6" />
                </div>
                <div className="font-display font-bold text-base text-white">
                  {t.profiles.vanillaTitle}
                </div>
                <p className="text-xs text-[var(--text-muted)] max-w-md leading-relaxed">
                  {t.profiles.vanillaDesc}
                </p>
              </div>
            ) : (
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
                {inspected.enabledMods.map((mid) => {
                  const inst = boot.state.installedMods.find((m) => m.id === mid);
                  const cat = catalog.find((c) => c.id === mid);
                  const title = inst?.name ?? cat?.name ?? mid;
                  return (
                    <button
                      key={mid}
                      onClick={() => onOpenMod?.(mid)}
                      className="text-left group rounded-2xl overflow-hidden bg-white/[0.025] hover:bg-white/[0.05] transition cursor-pointer"
                    >
                      <div className="relative aspect-[16/9] bg-black overflow-hidden">
                        <img
                          src={cat?.heroUrl ?? cat?.screenshots[0] ?? "/art/spiker_hero.jpg"}
                          alt={title}
                          className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                        />
                        <div className="absolute inset-0 bg-gradient-to-t from-black/90 via-black/25 to-transparent" />
                        <div className="absolute bottom-3 left-3.5 right-3.5 flex items-center gap-2.5">
                          <img
                            src={cat?.iconUrl ?? "/brand/app-icon.png"}
                            alt=""
                            className="w-8 h-8 rounded-xl object-cover border border-white/20 shrink-0"
                          />
                          <div className="min-w-0">
                            <div className="font-display text-xs font-bold text-white truncate">
                              {title}
                            </div>
                            <div className="text-[11px] text-slate-300">
                              {inst?.author ?? cat?.author ?? "FMRedux"} · v
                              {inst?.activeVersion ?? cat?.version ?? "1.0.0"}
                            </div>
                          </div>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      </main>
    </div>
  );
};
