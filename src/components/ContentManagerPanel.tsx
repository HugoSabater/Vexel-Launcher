import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  AlertTriangle,
  ArrowRightLeft,
  Check,
  Compass,
  Cpu,
  Download,
  ExternalLink,
  FileArchive,
  FolderPlus,
  Globe2,
  Info,
  Link2,
  Package,
  RefreshCw,
  Rocket,
  Search,
  Shuffle,
  Sparkles,
  Sun,
  Trash2,
  Upload,
  Wrench,
  X,
} from "lucide-react";
import { formatFriendlyError } from "../utils/errors";
import type {
  ContentItem,
  ContentKind,
  CrossInstanceImportResult,
  CrossInstanceImportSelection,
  CrossInstanceItem,
  LaunchProgressEvent,
  ModrinthProjectDetails,
  ModrinthSearchResult,
  ModrinthSort,
  OptimizationStackInfo,
  PerformancePreset,
  Profile,
} from "../types/launcher";

type ContentTab = "installed" | "recommended" | "resource_packs" | "shaders";
type DiscoveryChip =
  | "performance"
  | "visual"
  | "qol"
  | "world"
  | "resource_pack"
  | "shader"
  | "other_instances";
type LocalSort = "name" | "size" | "enabled";

interface StatusNotice {
  kind: "success" | "error" | "info";
  text: string;
}

interface ContentManagerPanelProps {
  profile: Profile;
  allProfiles: Profile[];
  onUpdateProfile: (updated: Profile) => Promise<boolean>;
  onListContent: (
    profileId: string,
    kind: ContentKind,
  ) => Promise<ContentItem[]>;
  onGetOptimizationStack: (
    profileId: string,
  ) => Promise<OptimizationStackInfo>;
  onGetDynamicRecommendations: (
    profileId: string,
    category: string,
    kind: ContentKind,
    offset?: number,
    sort?: ModrinthSort,
  ) => Promise<ModrinthSearchResult[]>;
  onSearchModrinth: (
    profileId: string,
    query: string,
    mcVersion: string,
    loader: string,
    kind: ContentKind,
    offset?: number,
    sort?: ModrinthSort,
  ) => Promise<ModrinthSearchResult[]>;
  onToggleContent: (
    profileId: string,
    kind: ContentKind,
    fileName: string,
    enable: boolean,
  ) => Promise<ContentItem>;
  onDeleteContent: (
    profileId: string,
    kind: ContentKind,
    fileName: string,
  ) => Promise<void>;
  onImportContent: (
    profileId: string,
    kind: ContentKind,
    sourcePath: string,
    autoClassify?: boolean,
  ) => Promise<ContentItem>;
  onImportContentBytes: (
    profileId: string,
    kind: ContentKind,
    fileName: string,
    bytes: number[],
    autoClassify?: boolean,
  ) => Promise<ContentItem>;
  onInjectPreset: (
    profileId: string,
    preset: PerformancePreset,
    onProgress: (ev: LaunchProgressEvent) => void,
  ) => Promise<string[]>;
  onInstallItem: (
    profileId: string,
    slug: string,
    kind: ContentKind,
    onProgress: (ev: LaunchProgressEvent) => void,
  ) => Promise<string[]>;
}

function normalizeId(raw: string): string {
  return raw.toLowerCase().replace(/[^a-z0-9]/g, "");
}

function hasInstalledSlug(items: ContentItem[], slug: string): boolean {
  const normSlug = normalizeId(slug);
  const normBase = normalizeId(
    slug.replace(/-(fabric|forge|neoforge)$/i, ""),
  );
  return items.some((item) => {
    if (item.slug) {
      const s = normalizeId(item.slug);
      if (s === normSlug || s === normBase) return true;
    }
    if (item.mod_id) {
      const m = normalizeId(item.mod_id);
      if (m === normSlug || m === normBase) return true;
      return false;
    }
    if (item.slug || item.project_id) return false;
    const f = item.file_name.toLowerCase();
    return (
      f.startsWith(`${slug.toLowerCase()}-`) ||
      f.startsWith(`${normBase}-`) ||
      f.startsWith(`${normBase}_`)
    );
  });
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatDownloads(dl: number): string {
  if (dl >= 1_000_000) return `${(dl / 1_000_000).toFixed(1)}M`;
  if (dl >= 1_000) return `${Math.round(dl / 1_000)}K`;
  return `${dl}`;
}

function kindDestinationLabel(kind: ContentKind): string {
  switch (kind) {
    case "mod":
      return "Mods";
    case "shader":
      return "Shaders";
    case "resource_pack":
      return "Resource Packs";
  }
}

function summarizeImportedItems(items: ContentItem[]): string {
  if (items.length === 1) {
    const item = items[0];
    return `Importado "${item.display_name}" en ${kindDestinationLabel(item.kind)}.`;
  }
  const counts: Record<ContentKind, number> = {
    mod: 0,
    resource_pack: 0,
    shader: 0,
  };
  for (const item of items) {
    counts[item.kind] += 1;
  }
  const parts: string[] = [];
  if (counts.mod > 0) parts.push(`${counts.mod} en Mods`);
  if (counts.resource_pack > 0)
    parts.push(`${counts.resource_pack} en Resource Packs`);
  if (counts.shader > 0) parts.push(`${counts.shader} en Shaders`);
  return `Importados ${items.length} archivos (${parts.join(", ")}).`;
}

function ContentThumb({
  iconUrl,
  alt,
  kind,
}: {
  iconUrl?: string | null;
  alt: string;
  kind: ContentKind;
}) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [iconUrl]);

  if (iconUrl && !failed) {
    return (
      <img
        src={iconUrl}
        alt={alt}
        onError={() => setFailed(true)}
        className="h-9 w-9 rounded-lg object-cover bg-[#080A0F] border border-white/[0.06] shrink-0"
      />
    );
  }

  return (
    <div className="h-9 w-9 rounded-lg bg-[#080A0F] border border-white/[0.06] flex items-center justify-center text-slate-500 shrink-0">
      {kind === "mod" ? (
        <Package className="h-4 w-4" />
      ) : kind === "shader" ? (
        <Sun className="h-4 w-4" />
      ) : (
        <FileArchive className="h-4 w-4" />
      )}
    </div>
  );
}

export function ContentManagerPanel({
  profile,
  allProfiles,
  onUpdateProfile,
  onListContent,
  onGetOptimizationStack,
  onGetDynamicRecommendations,
  onSearchModrinth,
  onToggleContent,
  onDeleteContent,
  onImportContent,
  onImportContentBytes,
  onInjectPreset,
  onInstallItem,
}: ContentManagerPanelProps) {
  const [activeTab, setActiveTab] = useState<ContentTab>("recommended");
  const [discoveryChip, setDiscoveryChip] = useState<DiscoveryChip>(() =>
    profile.loader === "vanilla" ? "resource_pack" : "performance",
  );
  const [installedMods, setInstalledMods] = useState<ContentItem[]>([]);
  const [resourcePacks, setResourcePacks] = useState<ContentItem[]>([]);
  const [shaderPacks, setShaderPacks] = useState<ContentItem[]>([]);
  const [optimizationStack, setOptimizationStack] =
    useState<OptimizationStackInfo | null>(null);

  const [dynamicFeed, setDynamicFeed] = useState<ModrinthSearchResult[]>([]);
  const [feedOffset, setFeedOffset] = useState(0);
  const [feedHasMore, setFeedHasMore] = useState(true);
  const [loadingFeed, setLoadingFeed] = useState(false);

  const [searchQuery, setSearchQuery] = useState("");
  const [searchKind, setSearchKind] = useState<ContentKind>(() =>
    profile.loader === "vanilla" ? "resource_pack" : "mod",
  );
  const [modrinthSort, setModrinthSort] = useState<ModrinthSort>("downloads");
  const [searchResults, setSearchResults] = useState<
    ModrinthSearchResult[] | null
  >(null);
  const [searchOffset, setSearchOffset] = useState(0);
  const [searchHasMore, setSearchHasMore] = useState(false);
  const [searching, setSearching] = useState(false);

  const [localQuery, setLocalQuery] = useState("");
  const [localSort, setLocalSort] = useState<LocalSort>("name");
  const [confirmDeleteFile, setConfirmDeleteFile] = useState<string | null>(
    null,
  );

  const [loading, setLoading] = useState(false);
  const [busySlug, setBusySlug] = useState<string | null>(null);
  const [switchingLoader, setSwitchingLoader] = useState(false);
  const [progress, setProgress] = useState<LaunchProgressEvent | null>(null);
  const [statusNotice, setStatusNotice] = useState<StatusNotice | null>(null);
  const [dragActive, setDragActive] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const [adaptingPackFile, setAdaptingPackFile] = useState<string | null>(null);
  const [depConfirm, setDepConfirm] = useState<{
    action: "disable" | "delete";
    item: ContentItem;
    kind: ContentKind;
  } | null>(null);

  const [detailModal, setDetailModal] = useState<{
    slug: string;
    title: string;
    loading: boolean;
    data: ModrinthProjectDetails | null;
    error: string | null;
  } | null>(null);
  const detailCacheRef = useRef<Map<string, ModrinthProjectDetails>>(new Map());

  const otherProfiles = useMemo(
    () => allProfiles.filter((p) => p.id !== profile.id),
    [allProfiles, profile.id],
  );
  const [crossModalOpen, setCrossModalOpen] = useState(false);
  const [crossSourceId, setCrossSourceId] = useState<string>("");
  const [crossItems, setCrossItems] = useState<CrossInstanceItem[]>([]);
  const [crossLoading, setCrossLoading] = useState(false);
  const [crossSelected, setCrossSelected] = useState<Record<string, boolean>>(
    {},
  );
  const [crossImporting, setCrossImporting] = useState(false);

  const activeTabRef = useRef<ContentTab>(activeTab);
  activeTabRef.current = activeTab;
  const localReqRef = useRef(0);
  const feedReqRef = useRef(0);
  const searchReqRef = useRef(0);

  // Reset search/transient state cleanly when switching profile or loader
  useEffect(() => {
    searchReqRef.current += 1;
    setSearchQuery("");
    setSearchResults(null);
    setSearchOffset(0);
    setSearchHasMore(false);
    setConfirmDeleteFile(null);
    setStatusNotice(null);
    setFeedOffset(0);
    if (profile.loader === "vanilla") {
      setDiscoveryChip("resource_pack");
      setSearchKind("resource_pack");
    } else {
      setDiscoveryChip((curr) =>
        curr === "resource_pack" ? "performance" : curr,
      );
      setSearchKind("mod");
    }
  }, [profile.id, profile.loader]);

  const refreshLocal = useCallback(async () => {
    const reqId = ++localReqRef.current;
    setLoading(true);
    try {
      const [mods, packs, shaders, stackInfo] = await Promise.all([
        onListContent(profile.id, "mod"),
        onListContent(profile.id, "resource_pack"),
        onListContent(profile.id, "shader"),
        onGetOptimizationStack(profile.id).catch(() => null),
      ]);
      if (reqId !== localReqRef.current) return;
      setInstalledMods(mods);
      setResourcePacks(packs);
      setShaderPacks(shaders);
      setOptimizationStack(stackInfo);
    } catch (err) {
      if (reqId !== localReqRef.current) return;
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo cargar tu contenido local."),
      });
    } finally {
      if (reqId === localReqRef.current) {
        setLoading(false);
      }
    }
  }, [
    onGetOptimizationStack,
    onListContent,
    profile.id,
    profile.loader,
    profile.mc_version,
  ]);

  const discoveryKind: ContentKind =
    discoveryChip === "resource_pack"
      ? "resource_pack"
      : discoveryChip === "shader"
        ? "shader"
        : "mod";

  const fetchFeedPage = useCallback(
    async (offset: number, append: boolean, sort: ModrinthSort) => {
      const reqId = ++feedReqRef.current;
      setLoadingFeed(true);
      try {
        if (discoveryChip === "other_instances") {
          const items = await invoke<ModrinthSearchResult[]>(
            "get_other_instances_recommendations",
            {
              profileId: profile.id,
              kind: profile.loader === "vanilla" ? "resource_pack" : "mod",
            },
          );
          if (reqId !== feedReqRef.current) return;
          setDynamicFeed(items);
          setFeedOffset(0);
          setFeedHasMore(false);
          return;
        }
        const items = await onGetDynamicRecommendations(
          profile.id,
          discoveryChip,
          discoveryKind,
          offset,
          sort,
        );
        if (reqId !== feedReqRef.current) return;
        if (append) {
          setDynamicFeed((prev) => {
            const seen = new Set(prev.map((p) => `${p.kind}:${p.slug}`));
            const merged = [...prev];
            for (const item of items) {
              if (!seen.has(`${item.kind}:${item.slug}`)) {
                merged.push(item);
              }
            }
            return merged;
          });
        } else {
          setDynamicFeed(items);
        }
        setFeedOffset(offset);
        setFeedHasMore(items.length >= 10);
      } catch {
        if (reqId !== feedReqRef.current) return;
        if (!append) setDynamicFeed([]);
        setFeedHasMore(false);
      } finally {
        if (reqId === feedReqRef.current) {
          setLoadingFeed(false);
        }
      }
    },
    [
      discoveryChip,
      discoveryKind,
      onGetDynamicRecommendations,
      profile.id,
      profile.loader,
    ],
  );

  const openProjectDetail = useCallback(
    async (slug: string, title: string) => {
      const cached = detailCacheRef.current.get(slug);
      if (cached) {
        setDetailModal({
          slug,
          title: cached.title,
          loading: false,
          data: cached,
          error: null,
        });
        return;
      }
      setDetailModal({ slug, title, loading: true, data: null, error: null });
      try {
        const data = await invoke<ModrinthProjectDetails>(
          "get_modrinth_project_details",
          { slugOrId: slug },
        );
        detailCacheRef.current.set(slug, data);
        setDetailModal({
          slug,
          title: data.title,
          loading: false,
          data,
          error: null,
        });
      } catch (err) {
        setDetailModal({
          slug,
          title,
          loading: false,
          data: null,
          error: formatFriendlyError(
            err,
            "No se pudo cargar la descripción completa desde Modrinth.",
          ),
        });
      }
    },
    [],
  );

  const loadCrossInstancePreview = useCallback(
    async (sourceId: string) => {
      if (!sourceId) return;
      setCrossLoading(true);
      setCrossItems([]);
      setCrossSelected({});
      try {
        const items = await invoke<CrossInstanceItem[]>(
          "preview_cross_instance_content",
          {
            sourceProfileId: sourceId,
            targetProfileId: profile.id,
          },
        );
        setCrossItems(items);
        const initialSel: Record<string, boolean> = {};
        for (const it of items) {
          if (!it.already_installed) {
            initialSel[`${it.kind}:${it.file_name}`] = true;
          }
        }
        setCrossSelected(initialSel);
      } catch (err) {
        setStatusNotice({
          kind: "error",
          text: formatFriendlyError(
            err,
            "No se pudo leer el contenido de la instancia seleccionada.",
          ),
        });
      } finally {
        setCrossLoading(false);
      }
    },
    [profile.id],
  );

  const openCrossInstanceModal = useCallback(() => {
    const first = otherProfiles[0]?.id ?? "";
    setCrossSourceId(first);
    setCrossModalOpen(true);
    if (first) {
      void loadCrossInstancePreview(first);
    }
  }, [loadCrossInstancePreview, otherProfiles]);

  const handleConfirmCrossImport = useCallback(async () => {
    if (!crossSourceId) return;
    const selections: CrossInstanceImportSelection[] = crossItems
      .filter((it) => crossSelected[`${it.kind}:${it.file_name}`])
      .map((it) => ({ kind: it.kind, file_name: it.file_name }));
    if (selections.length === 0) return;

    setCrossImporting(true);
    setBusySlug("cross-import");
    try {
      const ch = new Channel<LaunchProgressEvent>();
      ch.onmessage = (ev) => setProgress(ev);
      const res = await invoke<CrossInstanceImportResult>(
        "import_from_instance",
        {
          sourceProfileId: crossSourceId,
          targetProfileId: profile.id,
          selections,
          onProgress: ch,
        },
      );
      const parts: string[] = [];
      if (res.installed.length > 0) {
        parts.push(
          `${res.installed.length} descargados para MC ${profile.mc_version}`,
        );
      }
      if (res.copied_local.length > 0) {
        parts.push(`${res.copied_local.length} copiados localmente`);
      }
      if (res.incompatible.length > 0) {
        parts.push(
          `${res.incompatible.length} aún no disponibles (${res.incompatible.slice(0, 3).join(", ")}${res.incompatible.length > 3 ? "..." : ""})`,
        );
      }
      setStatusNotice({
        kind: res.incompatible.length > 0 && res.installed.length === 0 && res.copied_local.length === 0 ? "info" : "success",
        text:
          parts.length > 0
            ? `Importación completada: ${parts.join(" · ")}.`
            : "No había elementos nuevos que importar.",
      });
      setCrossModalOpen(false);
      await refreshLocal();
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo completar la importación."),
      });
    } finally {
      setCrossImporting(false);
      setBusySlug(null);
      setProgress(null);
    }
  }, [
    crossItems,
    crossSelected,
    crossSourceId,
    profile.id,
    profile.mc_version,
    refreshLocal,
  ]);

  const handleAdaptPack = useCallback(
    async (item: ContentItem) => {
      setAdaptingPackFile(item.file_name);
      try {
        const bakName = await invoke<string>("adapt_profile_resource_pack", {
          profileId: profile.id,
          fileName: item.file_name,
        });
        setStatusNotice({
          kind: "success",
          text: `"${item.display_name}" adaptado a Minecraft ${profile.mc_version} (respaldo guardado: ${bakName}).`,
        });
        await refreshLocal();
      } catch (err) {
        setStatusNotice({
          kind: "error",
          text: formatFriendlyError(err, "No se pudo adaptar el formato del pack."),
        });
      } finally {
        setAdaptingPackFile(null);
      }
    },
    [profile.id, profile.mc_version, refreshLocal],
  );

  useEffect(() => {
    void refreshLocal();
  }, [refreshLocal]);

  useEffect(() => {
    if (activeTab === "recommended" && searchResults === null) {
      void fetchFeedPage(0, false, modrinthSort);
    }
  }, [activeTab, fetchFeedPage, modrinthSort, searchResults]);

  // Native Tauri v2 Drag & Drop listener with smart .zip auto-classification
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (!active) return;
          if (event.payload.type === "over") {
            setDragActive(true);
          } else if (event.payload.type === "leave") {
            setDragActive(false);
          } else if (event.payload.type === "drop") {
            setDragActive(false);
            const paths = event.payload.paths;
            if (!paths || paths.length === 0) return;

            const currentTab = activeTabRef.current;
            const autoClassifyZip =
              currentTab === "recommended" || currentTab === "installed";
            const zipTargetKind: ContentKind =
              currentTab === "shaders" ? "shader" : "resource_pack";

            void (async () => {
              try {
                const importedItems: ContentItem[] = [];
                for (const fullPath of paths) {
                  const lower = fullPath.toLowerCase();
                  if (lower.endsWith(".jar") || lower.endsWith(".jar.disabled")) {
                    const item = await onImportContent(
                      profile.id,
                      "mod",
                      fullPath,
                      false,
                    );
                    importedItems.push(item);
                  } else if (
                    lower.endsWith(".zip") ||
                    lower.endsWith(".zip.disabled")
                  ) {
                    const item = await onImportContent(
                      profile.id,
                      zipTargetKind,
                      fullPath,
                      autoClassifyZip,
                    );
                    importedItems.push(item);
                  }
                }
                if (importedItems.length > 0 && active) {
                  setStatusNotice({
                    kind: "success",
                    text: summarizeImportedItems(importedItems),
                  });
                  await refreshLocal();
                }
              } catch (err) {
                if (active) {
                  setStatusNotice({
                    kind: "error",
                    text: formatFriendlyError(
                      err,
                      "No se pudo importar el archivo.",
                    ),
                  });
                }
              }
            })();
          }
        })
        .then((fn) => {
          if (active) {
            unlisten = fn;
          } else {
            fn();
          }
        })
        .catch(() => {
          // Browser preview fallback
        });
    } catch {
      // Browser preview fallback
    }
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [onImportContent, profile.id, refreshLocal]);

  const fpsPureTotal = optimizationStack?.total_count ?? 0;
  const fpsPureInstalledCount = optimizationStack?.installed_count ?? 0;
  const fpsPureInstalled =
    fpsPureTotal > 0 && fpsPureInstalledCount >= fpsPureTotal;
  const fpsHighlightNames = useMemo(() => {
    if (!optimizationStack || optimizationStack.mods.length === 0) {
      return profile.loader === "forge"
        ? "Embeddium, FerriteCore, ModernFix"
        : "Sodium, Lithium, FerriteCore";
    }
    return optimizationStack.mods
      .slice(0, 3)
      .map((m) => m.name)
      .join(", ");
  }, [optimizationStack, profile.loader]);

  const supportsC2me = optimizationStack?.supports_c2me ?? false;
  const supportsBobby = optimizationStack?.supports_bobby ?? false;
  const supportsDistantHorizons =
    optimizationStack?.supports_distant_horizons ??
    (profile.loader === "fabric" || profile.loader === "forge");

  const distantHorizonsInstalled = useMemo(
    () => hasInstalledSlug(installedMods, "distanthorizons"),
    [installedMods],
  );

  const c2meInstalled = useMemo(
    () => hasInstalledSlug(installedMods, "c2me-fabric"),
    [installedMods],
  );

  const bobbyInstalled = useMemo(
    () => hasInstalledSlug(installedMods, "bobby"),
    [installedMods],
  );

  const handleSwitchToFabric = async () => {
    setSwitchingLoader(true);
    try {
      const ok = await onUpdateProfile({ ...profile, loader: "fabric" });
      if (ok) {
        setStatusNotice({
          kind: "success",
          text: `Instancia cambiada a Fabric para Minecraft ${profile.mc_version}. Ya puedes instalar mods.`,
        });
      }
    } finally {
      setSwitchingLoader(false);
    }
  };

  const handleToggle = async (item: ContentItem, kind: ContentKind) => {
    try {
      const updated = await onToggleContent(
        profile.id,
        kind,
        item.file_name,
        !item.enabled,
      );
      const updater = (prev: ContentItem[]) =>
        prev.map((c) => (c.file_name === item.file_name ? updated : c));
      if (kind === "mod") {
        setInstalledMods(updater);
      } else if (kind === "resource_pack") {
        setResourcePacks(updater);
      } else {
        setShaderPacks(updater);
      }
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo cambiar el estado del archivo."),
      });
    }
  };

  const handleDelete = async (item: ContentItem, kind: ContentKind) => {
    try {
      await onDeleteContent(profile.id, kind, item.file_name);
      const remover = (prev: ContentItem[]) =>
        prev.filter((c) => c.file_name !== item.file_name);
      if (kind === "mod") {
        setInstalledMods(remover);
      } else if (kind === "resource_pack") {
        setResourcePacks(remover);
      } else {
        setShaderPacks(remover);
      }
      setConfirmDeleteFile(null);
      setStatusNotice({
        kind: "success",
        text: `Eliminado "${item.display_name}".`,
      });
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo eliminar el archivo."),
      });
    }
  };

  const handleManualImport = async (
    event: React.ChangeEvent<HTMLInputElement>,
  ) => {
    const files = Array.from(event.target.files ?? []);
    if (files.length === 0) return;
    const autoClassifyZip =
      activeTab === "recommended" || activeTab === "installed";
    const zipTargetKind: ContentKind =
      activeTab === "shaders" ? "shader" : "resource_pack";

    try {
      const importedItems: ContentItem[] = [];
      for (const file of files) {
        const lower = file.name.toLowerCase();
        const isZip = lower.endsWith(".zip") || lower.endsWith(".zip.disabled");
        const kind: ContentKind = isZip ? zipTargetKind : "mod";
        const buffer = await file.arrayBuffer();
        const item = await onImportContentBytes(
          profile.id,
          kind,
          file.name,
          Array.from(new Uint8Array(buffer)),
          isZip && autoClassifyZip,
        );
        importedItems.push(item);
      }
      if (importedItems.length > 0) {
        setStatusNotice({
          kind: "success",
          text: summarizeImportedItems(importedItems),
        });
        await refreshLocal();
      }
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo importar el archivo."),
      });
    } finally {
      if (fileInputRef.current) fileInputRef.current.value = "";
    }
  };

  const executeSearch = async (
    query: string,
    kind: ContentKind,
    offset: number,
    sort: ModrinthSort,
    append: boolean,
  ) => {
    const q = query.trim();
    if (!q) {
      searchReqRef.current += 1;
      setSearchResults(null);
      setSearchOffset(0);
      setSearchHasMore(false);
      return;
    }
    const reqId = ++searchReqRef.current;
    setSearching(true);
    setStatusNotice(null);
    try {
      const hits = await onSearchModrinth(
        profile.id,
        q,
        profile.mc_version,
        profile.loader,
        kind,
        offset,
        sort,
      );
      if (reqId !== searchReqRef.current) return;
      if (append) {
        setSearchResults((prev) => {
          const base = prev ?? [];
          const seen = new Set(base.map((r) => `${r.kind}:${r.slug}`));
          const merged = [...base];
          for (const h of hits) {
            if (!seen.has(`${h.kind}:${h.slug}`)) {
              merged.push(h);
            }
          }
          return merged;
        });
      } else {
        setSearchResults(hits);
      }
      setSearchOffset(offset);
      setSearchHasMore(hits.length >= 12);
    } catch (err) {
      if (reqId !== searchReqRef.current) return;
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo completar la búsqueda."),
      });
    } finally {
      if (reqId === searchReqRef.current) {
        setSearching(false);
      }
    }
  };

  const handleSearchSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    await executeSearch(searchQuery, searchKind, 0, modrinthSort, false);
  };

  const handleRefreshSuggestions = async () => {
    const nextOffset = feedHasMore ? feedOffset + 10 : 0;
    try {
      const items = await onGetDynamicRecommendations(
        profile.id,
        discoveryChip,
        discoveryKind,
        nextOffset,
        modrinthSort,
      );
      if (items.length === 0 && nextOffset > 0) {
        await fetchFeedPage(0, false, modrinthSort);
      } else {
        setDynamicFeed(items);
        setFeedOffset(nextOffset);
        setFeedHasMore(items.length >= 10);
      }
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudieron renovar las sugerencias."),
      });
    }
  };

  const handleLoadMore = async () => {
    if (searchResults !== null) {
      await executeSearch(
        searchQuery,
        searchKind,
        searchOffset + 12,
        modrinthSort,
        true,
      );
    } else {
      await fetchFeedPage(feedOffset + 10, true, modrinthSort);
    }
  };

  const handlePreset = async (preset: PerformancePreset) => {
    setBusySlug(preset);
    setStatusNotice(null);
    try {
      const installed = await onInjectPreset(profile.id, preset, (ev) =>
        setProgress(ev),
      );
      setStatusNotice({
        kind: "success",
        text: `Listo: se instalaron ${installed.length} archivos correctamente.`,
      });
      await refreshLocal();
      await fetchFeedPage(feedOffset, false, modrinthSort);
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, "No se pudo instalar el paquete."),
      });
    } finally {
      setBusySlug(null);
      setProgress(null);
    }
  };

  const handleInstallSingle = async (item: ModrinthSearchResult) => {
    setBusySlug(item.slug);
    setStatusNotice(null);
    try {
      const installed = await onInstallItem(
        profile.id,
        item.slug,
        item.kind,
        (ev) => setProgress(ev),
      );
      setStatusNotice({
        kind: "success",
        text:
          installed.length > 1
            ? `Instalado "${item.title}" junto con ${installed.length - 1} complemento(s) necesario(s).`
            : `Instalado "${item.title}" correctamente.`,
      });
      await refreshLocal();
      if (searchResults) {
        setSearchResults((prev) =>
          prev
            ? prev.map((r) =>
                r.slug === item.slug ? { ...r, installed: true } : r,
              )
            : null,
        );
      } else {
        setDynamicFeed((prev) => prev.filter((r) => r.slug !== item.slug));
      }
    } catch (err) {
      setStatusNotice({
        kind: "error",
        text: formatFriendlyError(err, `No se pudo instalar "${item.title}".`),
      });
    } finally {
      setBusySlug(null);
      setProgress(null);
    }
  };

  const displayList = searchResults ?? dynamicFeed;
  const canLoadMore = searchResults !== null ? searchHasMore : feedHasMore;

  const currentLocalKind: ContentKind =
    activeTab === "resource_packs"
      ? "resource_pack"
      : activeTab === "shaders"
        ? "shader"
        : "mod";

  const filteredLocalItems = useMemo(() => {
    const raw =
      activeTab === "resource_packs"
        ? resourcePacks
        : activeTab === "shaders"
          ? shaderPacks
          : installedMods;
    const q = localQuery.trim().toLowerCase();
    const filtered = q
      ? raw.filter(
          (item) =>
            item.display_name.toLowerCase().includes(q) ||
            item.file_name.toLowerCase().includes(q) ||
            (item.mod_id?.toLowerCase().includes(q) ?? false),
        )
      : [...raw];

    filtered.sort((a, b) => {
      if (localSort === "size") return b.size_bytes - a.size_bytes;
      if (localSort === "enabled") {
        if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
      }
      return a.display_name.localeCompare(b.display_name);
    });
    return filtered;
  }, [activeTab, installedMods, resourcePacks, shaderPacks, localQuery, localSort]);

  return (
    <div className="h-full overflow-y-auto px-6 py-5 bg-[#07090D]">
      <input
        ref={fileInputRef}
        type="file"
        multiple
        accept=".jar,.zip"
        onChange={(e) => void handleManualImport(e)}
        className="hidden"
      />

      <div className="max-w-5xl mx-auto space-y-5">
        {/* Header & Segmented Tabs */}
        <div className="flex flex-col lg:flex-row lg:items-center lg:justify-between gap-3">
          <div>
            <h1 className="text-[18px] font-semibold tracking-tight text-white">
              Mods, Resource Packs y Shaders
            </h1>
            <p className="text-[11px] font-mono text-slate-500">
              {profile.name} · Minecraft {profile.mc_version} ({profile.loader})
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex rounded-lg bg-[#0D1118] border border-white/[0.06] p-0.5">
              <button
                type="button"
                onClick={() => {
                  setActiveTab("installed");
                  setConfirmDeleteFile(null);
                }}
                className={`rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors ${
                  activeTab === "installed"
                    ? "bg-[#121722] text-[var(--accent-primary)] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                Instalados ({installedMods.length})
              </button>
              <button
                type="button"
                onClick={() => setActiveTab("recommended")}
                className={`rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors ${
                  activeTab === "recommended"
                    ? "bg-[#121722] text-[var(--accent-primary)] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                Recomendados
              </button>
              <button
                type="button"
                onClick={() => {
                  setActiveTab("resource_packs");
                  setConfirmDeleteFile(null);
                }}
                className={`rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors ${
                  activeTab === "resource_packs"
                    ? "bg-[#121722] text-[var(--accent-primary)] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                Packs ({resourcePacks.length})
              </button>
              <button
                type="button"
                onClick={() => {
                  setActiveTab("shaders");
                  setConfirmDeleteFile(null);
                }}
                className={`rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors ${
                  activeTab === "shaders"
                    ? "bg-[#121722] text-[var(--accent-primary)] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                Shaders ({shaderPacks.length})
              </button>
            </div>

            {otherProfiles.length > 0 && (
              <button
                type="button"
                onClick={openCrossInstanceModal}
                className="h-8 px-3 rounded-lg bg-[#121722] hover:bg-[#171D2B] border border-white/[0.07] inline-flex items-center gap-1.5 text-xs font-medium text-slate-200 transition-colors"
                title="Traer mods, resource packs o shaders de otra instancia con resolución automática de versión"
              >
                <ArrowRightLeft className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                Traer de otra instancia
              </button>
            )}

            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              className="h-8 px-3 rounded-lg bg-[#121722] hover:bg-[#171D2B] border border-white/[0.07] inline-flex items-center gap-1.5 text-xs font-medium text-slate-200 transition-colors"
            >
              <FolderPlus className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              Importar
            </button>

            <button
              type="button"
              onClick={() => {
                void refreshLocal();
                if (activeTab === "recommended" && searchResults === null) {
                  void fetchFeedPage(feedOffset, false, modrinthSort);
                }
              }}
              title="Recargar"
              className="h-8 w-8 rounded-lg bg-[#121722] hover:bg-[#171D2B] border border-white/[0.07] flex items-center justify-center text-slate-400 hover:text-white transition-colors"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${loading || loadingFeed ? "animate-spin" : ""}`}
              />
            </button>
          </div>
        </div>

        {dragActive && (
          <div className="rounded-xl border-2 border-dashed border-[var(--accent-primary)] bg-[var(--accent-soft)] p-4 text-center text-xs font-medium text-[var(--accent-primary)]">
            {activeTab === "shaders"
              ? "Suelta tus archivos .zip aquí para añadirlos a Shaders"
              : activeTab === "resource_packs"
                ? "Suelta tus archivos .zip aquí para añadirlos a Resource Packs"
                : "Suelta archivos .jar o .zip aquí (mods, shaders y resource packs se clasifican automáticamente)"}
          </div>
        )}

        {progress && busySlug && (
          <div className="rounded-xl forge-card px-4 py-3 space-y-1.5">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-[var(--accent-primary)]">
                {progress.phase}
              </span>
              <span className="font-mono text-slate-300">
                {progress.completed}/{progress.total}
              </span>
            </div>
            <div className="text-[11px] text-slate-400 truncate">
              {progress.detail}
            </div>
          </div>
        )}

        {/* Dismissible Success / Error Status Banner */}
        {statusNotice && (
          <div
            className={`rounded-xl border px-4 py-2.5 text-xs flex items-center justify-between gap-3 ${
              statusNotice.kind === "error"
                ? "bg-rose-500/10 border-rose-500/35 text-rose-200"
                : statusNotice.kind === "success"
                  ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-200"
                  : "forge-panel text-slate-200"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              {statusNotice.kind === "error" ? (
                <AlertTriangle className="h-3.5 w-3.5 text-rose-400 shrink-0" />
              ) : statusNotice.kind === "success" ? (
                <Check className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
              ) : (
                <Info className="h-3.5 w-3.5 text-[var(--accent-primary)] shrink-0" />
              )}
              <span className="leading-relaxed">{statusNotice.text}</span>
            </div>
            <button
              type="button"
              aria-label="Cerrar aviso"
              onClick={() => setStatusNotice(null)}
              className="p-0.5 rounded text-current opacity-70 hover:opacity-100 shrink-0 transition-opacity"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {/* Helpful Vanilla Banner explaining Mods require Fabric */}
        {profile.loader === "vanilla" &&
          (activeTab === "recommended" || activeTab === "installed") && (
            <div className="rounded-xl bg-[#0D1118] border border-[var(--accent-border)] p-4 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3.5">
              <div className="flex items-start gap-3 min-w-0">
                <div className="h-8 w-8 rounded-lg bg-[var(--accent-soft)] flex items-center justify-center text-[var(--accent-primary)] shrink-0 mt-0.5">
                  <Info className="h-4 w-4" />
                </div>
                <div className="space-y-0.5">
                  <h2 className="text-[13px] font-semibold text-white">
                    Esta instancia usa Minecraft Vanilla (sin mods)
                  </h2>
                  <p className="text-xs text-slate-400 leading-relaxed">
                    Para instalar mods necesitas cambiar la instancia a{" "}
                    <span className="text-slate-200 font-medium">Fabric</span>.
                    Tus mundos seguirán ahí, o también puedes instalar Resource
                    Packs en Vanilla.
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  disabled={switchingLoader}
                  onClick={() => void handleSwitchToFabric()}
                  className="btn-accent rounded-lg px-3.5 py-1.5 text-xs font-semibold disabled:opacity-50"
                >
                  {switchingLoader ? "Cambiando..." : "Cambiar a Fabric"}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setActiveTab("recommended");
                    setSearchResults(null);
                    setDiscoveryChip("resource_pack");
                    setSearchKind("resource_pack");
                  }}
                  className="rounded-lg bg-white/[0.06] hover:bg-white/[0.1] px-3 py-1.5 text-xs font-medium text-slate-200 transition-colors"
                >
                  Ver Resource Packs
                </button>
              </div>
            </div>
          )}

        {/* TAB: RECOMENDADOS & SMART SEARCH */}
        {activeTab === "recommended" && (
          <div className="space-y-5">
            {/* Performance & Chunk Presets (Fabric, Forge & NeoForge) */}
            {(profile.loader === "fabric" ||
              profile.loader === "forge" ||
              profile.loader === "neo_forge") && (
              <div className="grid grid-cols-1 md:grid-cols-2 items-start gap-3">
                {fpsPureTotal > 0 &&
                  (fpsPureInstalled ? (
                    <div className="rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] px-4 py-3 flex items-center justify-between gap-2">
                      <span className="inline-flex items-center gap-2 text-[13px] font-medium text-[var(--accent-primary)]">
                        <Check className="h-4 w-4" />
                        Pack de FPS instalado ({fpsPureTotal} mods)
                      </span>
                      <button
                        type="button"
                        disabled={busySlug !== null}
                        onClick={() => void handlePreset("fps_pure")}
                        className="rounded-md bg-[#07090D]/70 hover:bg-[#07090D] px-2.5 py-1 text-[11px] font-medium text-slate-200 transition-colors"
                      >
                        Actualizar
                      </button>
                    </div>
                  ) : (
                    <div className="rounded-xl forge-card p-4 flex flex-col justify-between gap-3.5">
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between gap-2">
                          <span className="inline-flex items-center gap-1.5 text-[13px] font-semibold text-white">
                            <Rocket className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                            Pack de FPS (Recomendado)
                          </span>
                          <span className="rounded bg-[var(--accent-soft)] px-2 py-0.5 text-[10px] font-mono text-[var(--accent-primary)]">
                            {fpsPureInstalledCount > 0
                              ? `${fpsPureInstalledCount}/${fpsPureTotal} mods`
                              : `${fpsPureTotal} mods`}
                          </span>
                        </div>
                        <p className="text-xs text-slate-400 leading-relaxed">
                          Aumenta al máximo los FPS y elimina tirones con{" "}
                          {fpsHighlightNames} y los optimizadores esenciales
                          para{" "}
                          {profile.loader === "forge"
                            ? "Forge"
                            : profile.loader === "neo_forge"
                              ? "NeoForge"
                              : "Fabric"}{" "}
                          {profile.mc_version}.
                        </p>
                      </div>
                      <button
                        type="button"
                        disabled={busySlug !== null}
                        onClick={() => void handlePreset("fps_pure")}
                        className="btn-accent w-full rounded-lg disabled:opacity-45 py-2 text-xs font-semibold transition-colors"
                      >
                        {busySlug === "fps_pure"
                          ? "Instalando Pack de FPS..."
                          : fpsPureInstalledCount > 0
                            ? "Completar Pack de FPS"
                            : "Instalar Pack de FPS"}
                      </button>
                    </div>
                  ))}

                {supportsC2me &&
                  (c2meInstalled ? (
                    <div className="rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] px-4 py-3 flex items-center justify-between gap-2">
                      <span className="inline-flex items-center gap-2 text-[13px] font-medium text-[var(--accent-primary)]">
                        <Check className="h-4 w-4" />
                        Carga rápida de terreno instalada
                      </span>
                      <button
                        type="button"
                        onClick={() => setActiveTab("installed")}
                        className="rounded-md bg-[#07090D]/70 hover:bg-[#07090D] px-2.5 py-1 text-[11px] font-medium text-slate-200 transition-colors"
                      >
                        Gestionar
                      </button>
                    </div>
                  ) : (
                    <div className="rounded-xl forge-card p-4 flex flex-col justify-between gap-3.5">
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between gap-2">
                          <span className="inline-flex items-center gap-1.5 text-[13px] font-semibold text-white">
                            <Cpu className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                            Carga rápida de terreno
                          </span>
                          <span className="rounded bg-[var(--accent-soft)] px-2 py-0.5 text-[10px] font-mono text-[var(--accent-primary)]">
                            C2ME
                          </span>
                        </div>
                        <p className="text-xs text-slate-400 leading-relaxed">
                          Genera y carga el mapa mucho más rápido en un jugador,
                          ideal para volar con élitros o explorar sin esperas.
                        </p>
                      </div>
                      <button
                        type="button"
                        disabled={busySlug !== null}
                        onClick={() => void handlePreset("c2me_chunk_accel")}
                        className="w-full rounded-lg bg-white/[0.05] hover:bg-white/[0.09] disabled:opacity-45 py-2 text-xs font-semibold text-[var(--accent-primary)] transition-colors"
                      >
                        {busySlug === "c2me_chunk_accel"
                          ? "Instalando C2ME..."
                          : "Añadir carga rápida"}
                      </button>
                    </div>
                  ))}

                {supportsBobby &&
                  (bobbyInstalled ? (
                    <div className="rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] px-4 py-3 flex items-center justify-between gap-2">
                      <span className="inline-flex items-center gap-2 text-[13px] font-medium text-[var(--accent-primary)]">
                        <Check className="h-4 w-4" />
                        Ver más lejos en servidores (Bobby) instalado
                      </span>
                      <button
                        type="button"
                        onClick={() => setActiveTab("installed")}
                        className="rounded-md bg-[#07090D]/70 hover:bg-[#07090D] px-2.5 py-1 text-[11px] font-medium text-slate-200 transition-colors"
                      >
                        Gestionar
                      </button>
                    </div>
                  ) : (
                    <div className="rounded-xl forge-card p-4 flex flex-col justify-between gap-3.5">
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between gap-2">
                          <span className="inline-flex items-center gap-1.5 text-[13px] font-semibold text-white">
                            <Globe2 className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                            Ver más lejos en servidores
                          </span>
                          <span className="rounded bg-[var(--accent-soft)] px-2 py-0.5 text-[10px] font-mono text-[var(--accent-primary)]">
                            Bobby
                          </span>
                        </div>
                        <p className="text-xs text-slate-400 leading-relaxed">
                          Recuerda las zonas que ya visitaste para ver mucho más
                          lejos del límite normal en servidores multijugador.
                        </p>
                      </div>
                      <button
                        type="button"
                        disabled={busySlug !== null}
                        onClick={() => void handlePreset("bobby_multiplayer")}
                        className="w-full rounded-lg bg-white/[0.05] hover:bg-white/[0.09] disabled:opacity-45 py-2 text-xs font-semibold text-[var(--accent-primary)] transition-colors"
                      >
                        {busySlug === "bobby_multiplayer"
                          ? "Instalando Bobby..."
                          : "Añadir Bobby"}
                      </button>
                    </div>
                  ))}

                {supportsDistantHorizons &&
                  (distantHorizonsInstalled ? (
                    <div className="rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] px-4 py-3 flex items-center justify-between gap-2">
                      <span className="inline-flex items-center gap-2 text-[13px] font-medium text-[var(--accent-primary)]">
                        <Check className="h-4 w-4" />
                        Horizonte infinito (Distant Horizons) instalado
                      </span>
                      <button
                        type="button"
                        onClick={() => setActiveTab("installed")}
                        className="rounded-md bg-[#07090D]/70 hover:bg-[#07090D] px-2.5 py-1 text-[11px] font-medium text-slate-200 transition-colors"
                      >
                        Gestionar
                      </button>
                    </div>
                  ) : (
                    <div className="rounded-xl forge-card p-4 flex flex-col justify-between gap-3.5">
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between gap-2">
                          <span className="inline-flex items-center gap-1.5 text-[13px] font-semibold text-white">
                            <Compass className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                            Horizonte infinito (Distant Horizons)
                          </span>
                          <span className="rounded bg-[var(--accent-soft)] px-2 py-0.5 text-[10px] font-mono text-[var(--accent-primary)]">
                            Distancia extrema
                          </span>
                        </div>
                        <p className="text-xs text-slate-400 leading-relaxed">
                          Permite ver montañas y paisajes a distancias enormes
                          sin hundir el rendimiento.
                        </p>
                      </div>
                      <button
                        type="button"
                        disabled={busySlug !== null}
                        onClick={() => void handlePreset("distant_horizons")}
                        className="w-full rounded-lg bg-white/[0.05] hover:bg-white/[0.09] disabled:opacity-45 py-2 text-xs font-semibold text-[var(--accent-primary)] transition-colors"
                      >
                        {busySlug === "distant_horizons"
                          ? "Instalando Distant Horizons..."
                          : "Añadir Distant Horizons"}
                      </button>
                    </div>
                  ))}
              </div>
            )}

            {/* Smart Modrinth Search Bar + Sort */}
            <form
              onSubmit={(e) => void handleSearchSubmit(e)}
              className="flex flex-wrap items-center gap-2"
            >
              <div className="relative flex-1 min-w-[200px]">
                <Search className="h-3.5 w-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={searchQuery}
                  onChange={(e) => {
                    setSearchQuery(e.target.value);
                    if (!e.target.value.trim()) {
                      setSearchResults(null);
                      setSearchOffset(0);
                      setSearchHasMore(false);
                    }
                  }}
                  placeholder={`Buscar contenido para Minecraft ${profile.mc_version}...`}
                  className="w-full rounded-lg bg-[#0D1118] border border-white/[0.08] pl-9 pr-3 py-2 text-[13px] text-white placeholder:text-slate-500 focus:border-[var(--accent-primary)] focus:outline-none"
                />
              </div>

              <select
                value={searchKind}
                onChange={(e) => setSearchKind(e.target.value as ContentKind)}
                className="rounded-lg bg-[#0D1118] border border-white/[0.08] px-3 py-2 text-xs text-slate-200 focus:border-[var(--accent-primary)] focus:outline-none"
              >
                <option value="mod">Mods</option>
                <option value="resource_pack">Resource Packs</option>
                <option value="shader">Shaders</option>
              </select>

              <select
                value={modrinthSort}
                onChange={(e) => {
                  const nextSort = e.target.value as ModrinthSort;
                  setModrinthSort(nextSort);
                  if (searchResults !== null && searchQuery.trim()) {
                    void executeSearch(
                      searchQuery,
                      searchKind,
                      0,
                      nextSort,
                      false,
                    );
                  }
                }}
                title="Ordenar resultados"
                className="rounded-lg bg-[#0D1118] border border-white/[0.08] px-3 py-2 text-xs text-slate-200 focus:border-[var(--accent-primary)] focus:outline-none"
              >
                <option value="downloads">Más descargados</option>
                <option value="relevance">Relevancia</option>
                <option value="newest">Más recientes</option>
                <option value="updated">Actualizados</option>
              </select>

              <button
                type="submit"
                disabled={searching}
                className="rounded-lg bg-[#121722] hover:bg-[#171D2B] border border-white/[0.08] px-4 py-2 text-xs font-medium text-white disabled:opacity-50 transition-colors"
              >
                {searching ? "Buscando..." : "Buscar"}
              </button>
            </form>

            {/* Dynamic Discovery Filter Chips */}
            {!searchResults && (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-1.5">
                  {(
                    [
                      { id: "performance", label: "Rendimiento" },
                      { id: "visual", label: "Visual y Ambiente" },
                      { id: "qol", label: "Calidad de Vida" },
                      { id: "world", label: "Mundo y Aventura" },
                      { id: "resource_pack", label: "Resource Packs" },
                      { id: "shader", label: "Shaders" },
                      ...(otherProfiles.length > 0
                        ? [
                            {
                              id: "other_instances" as DiscoveryChip,
                              label: "De tus otras instancias",
                            },
                          ]
                        : []),
                    ] as { id: DiscoveryChip; label: string }[]
                  ).map((chip) => (
                    <button
                      key={chip.id}
                      type="button"
                      onClick={() => setDiscoveryChip(chip.id)}
                      className={`rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                        discoveryChip === chip.id
                          ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                          : "bg-white/[0.03] text-slate-400 hover:text-slate-200 hover:bg-white/[0.06]"
                      }`}
                    >
                      {chip.label}
                    </button>
                  ))}
                </div>

                <button
                  type="button"
                  disabled={loadingFeed}
                  onClick={() => void handleRefreshSuggestions()}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[#121722] hover:bg-[#171D2B] border border-white/[0.07] px-3 py-1.5 text-xs font-medium text-slate-200 disabled:opacity-45 transition-colors"
                >
                  <Shuffle className="h-3 w-3 text-[var(--accent-primary)]" />
                  Renovar sugerencias
                </button>
              </div>
            )}

            {/* Dynamic "Te podría gustar" / Search Results Grid */}
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-slate-400">
                  <Sparkles className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  {searchResults
                    ? `Resultados (${searchResults.length})`
                    : `Te podría gustar · Minecraft ${profile.mc_version}`}
                </span>
                {searchResults && (
                  <button
                    type="button"
                    onClick={() => {
                      setSearchQuery("");
                      setSearchResults(null);
                      setSearchOffset(0);
                      setSearchHasMore(false);
                    }}
                    className="text-xs text-[var(--accent-primary)] hover:underline"
                  >
                    Volver a recomendaciones
                  </button>
                )}
              </div>

              {/* Smart Fullbright / Gamma hint on Fabric/NeoForge */}
              {searchResults !== null &&
                profile.loader !== "vanilla" &&
                /(fullbright|gamma|brillo)/i.test(searchQuery) &&
                !hasInstalledSlug(installedMods, "gamma-utils") && (
                  <div className="rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)] px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0">
                      <p className="text-xs font-semibold text-white">
                        ¿Buscas Fullbright en {profile.loader === "fabric" ? "Fabric" : profile.loader === "neo_forge" ? "NeoForge" : "Forge"}?
                      </p>
                      <p className="text-[11px] text-slate-300 mt-0.5">
                        Los Resource Packs de Fullbright de OptiFine no funcionan con Sodium. Usa el mod cliente <strong className="text-white">Gamma Utils</strong>.
                      </p>
                    </div>
                    <button
                      type="button"
                      disabled={busySlug !== null}
                      onClick={() =>
                        void handleInstallSingle({
                          slug: "gamma-utils",
                          title: "Gamma Utils",
                          description: "Fullbright configurable con tecla",
                          icon_url: null,
                          downloads: 0,
                          categories: [],
                          compatible: true,
                          compatibility_note: null,
                          installed: false,
                          kind: "mod",
                        })
                      }
                      className="shrink-0 btn-accent rounded-lg px-3 py-1.5 text-xs font-semibold disabled:opacity-45"
                    >
                      {busySlug === "gamma-utils"
                        ? "Instalando..."
                        : "Instalar Gamma Utils"}
                    </button>
                  </div>
                )}

              {loadingFeed && displayList.length === 0 && !searchResults ? (
                <div className="rounded-xl forge-panel p-6 text-center text-xs text-slate-400">
                  Buscando...
                </div>
              ) : displayList.length === 0 ? (
                <div className="rounded-xl forge-panel p-6 text-center text-xs text-slate-400">
                  No se encontraron resultados nuevos para esta categoría.
                </div>
              ) : (
                <>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
                    {displayList.map((item) => {
                      const isInstalling = busySlug === item.slug;
                      const disabledByLoader =
                        item.kind === "mod" && profile.loader === "vanilla";

                      return (
                        <div
                          key={`${item.kind}-${item.slug}`}
                          className="rounded-xl forge-card-interactive p-3.5 flex items-center justify-between gap-3"
                        >
                          <div className="min-w-0 flex items-center gap-3">
                            {item.icon_url ? (
                              <img
                                src={item.icon_url}
                                alt={item.title}
                                className="h-10 w-10 rounded-lg object-cover shrink-0 bg-[#07090D] border border-white/[0.06]"
                              />
                            ) : (
                              <div className="h-10 w-10 rounded-lg bg-[#07090D] border border-white/[0.06] flex items-center justify-center text-[var(--accent-primary)] shrink-0">
                                {item.kind === "mod" ? (
                                  <Package className="h-4 w-4" />
                                ) : item.kind === "shader" ? (
                                  <Sun className="h-4 w-4" />
                                ) : (
                                  <FileArchive className="h-4 w-4" />
                                )}
                              </div>
                            )}

                            <div className="min-w-0 space-y-0.5">
                              <div className="flex items-center gap-2 flex-wrap">
                                <span className="text-[13px] font-semibold text-white truncate selectable-text">
                                  {item.title}
                                </span>
                                <span className="shrink-0 text-[10px] font-mono text-slate-500">
                                  {formatDownloads(item.downloads)} descargas
                                </span>
                              </div>
                              <p className="text-xs text-slate-400 line-clamp-2 selectable-text">
                                {item.description}
                              </p>
                              <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                                <button
                                  type="button"
                                  onClick={() =>
                                    void openProjectDetail(item.slug, item.title)
                                  }
                                  className="text-[11px] font-medium text-[var(--accent-primary)] hover:underline"
                                >
                                  Ver más
                                </button>
                                {!item.compatible && item.compatibility_note && (
                                  <span className="inline-flex items-center gap-1 rounded bg-[#F59E0B]/12 px-1.5 py-0.5 text-[10px] font-mono text-[#F59E0B] selectable-text">
                                    <AlertTriangle className="h-2.5 w-2.5" />
                                    {item.compatibility_note}
                                  </span>
                                )}
                                {item.performance_warning && (
                                  <span className="inline-flex items-center gap-1 rounded bg-[#F59E0B]/10 px-1.5 py-0.5 text-[10px] text-[#F59E0B] selectable-text">
                                    <AlertTriangle className="h-2.5 w-2.5" />
                                    {item.performance_warning}
                                  </span>
                                )}
                              </div>
                            </div>
                          </div>

                          {item.installed ? (
                            <span className="shrink-0 inline-flex items-center gap-1 rounded-lg bg-[var(--accent-soft)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--accent-primary)]">
                              <Check className="h-3 w-3" />
                              Instalado
                            </span>
                          ) : (
                            <button
                              type="button"
                              disabled={
                                busySlug !== null ||
                                disabledByLoader ||
                                !item.compatible
                              }
                              title={
                                disabledByLoader
                                  ? "Cambia la instancia a Fabric para instalar mods"
                                  : undefined
                              }
                              onClick={() => void handleInstallSingle(item)}
                              className="shrink-0 inline-flex items-center gap-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.11] disabled:opacity-40 px-3 py-1.5 text-xs font-medium text-white transition-colors"
                            >
                              <Download className="h-3 w-3 text-[var(--accent-primary)]" />
                              {isInstalling ? "..." : "Instalar"}
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>

                  {canLoadMore && (
                    <div className="pt-1 flex justify-center">
                      <button
                        type="button"
                        disabled={loadingFeed || searching}
                        onClick={() => void handleLoadMore()}
                        className="rounded-lg bg-[#121722] hover:bg-[#171D2B] border border-white/[0.07] px-5 py-2 text-xs font-medium text-slate-200 disabled:opacity-45 transition-colors"
                      >
                        {loadingFeed || searching
                          ? "Cargando..."
                          : "Cargar más resultados"}
                      </button>
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
        )}

        {/* TAB: INSTALADOS / RESOURCE PACKS / SHADERS */}
        {(activeTab === "installed" ||
          activeTab === "resource_packs" ||
          activeTab === "shaders") && (
          <div className="space-y-3.5">
            {/* Shaders synergy banner when Iris/Oculus is missing */}
            {activeTab === "shaders" &&
              shaderPacks.length > 0 &&
              profile.loader !== "vanilla" &&
              !hasInstalledSlug(
                installedMods,
                profile.loader === "forge" ? "oculus" : "iris",
              ) && (
                <div className="rounded-xl bg-amber-500/10 border border-amber-500/30 px-4 py-3 flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-start gap-2.5 min-w-0">
                    <Sun className="h-4 w-4 text-amber-400 shrink-0 mt-0.5" />
                    <div className="min-w-0">
                      <p className="text-xs font-semibold text-amber-200">
                        Te falta el motor de shaders ({profile.loader === "forge" ? "Oculus" : "Iris Shaders"})
                      </p>
                      <p className="text-[11px] text-amber-200/80 mt-0.5">
                        Tienes shaders descargados, pero Minecraft no podrá activarlos hasta instalar {profile.loader === "forge" ? "Oculus" : "Iris Shaders"}.
                      </p>
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={busySlug !== null}
                    onClick={() => {
                      const slug = profile.loader === "forge" ? "oculus" : "iris";
                      const title = profile.loader === "forge" ? "Oculus" : "Iris Shaders";
                      void handleInstallSingle({
                        slug,
                        title,
                        description: "Motor de shaders moderno",
                        icon_url: null,
                        downloads: 0,
                        categories: [],
                        compatible: true,
                        compatibility_note: null,
                        installed: false,
                        kind: "mod",
                      });
                    }}
                    className="shrink-0 btn-accent rounded-lg px-3 py-1.5 text-xs font-semibold disabled:opacity-45"
                  >
                    {busySlug === "iris" || busySlug === "oculus"
                      ? "Instalando..."
                      : `Instalar ${profile.loader === "forge" ? "Oculus" : "Iris Shaders"}`}
                  </button>
                </div>
              )}

            {/* Local Search & Sort Controls */}
            <div className="flex flex-wrap items-center gap-2">
              <div className="relative flex-1 min-w-[200px]">
                <Search className="h-3.5 w-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={localQuery}
                  onChange={(e) => setLocalQuery(e.target.value)}
                  placeholder="Filtrar por nombre..."
                  className="w-full rounded-lg bg-[#0D1118] border border-white/[0.08] pl-9 pr-3 py-2 text-[13px] text-white placeholder:text-slate-500 focus:border-[var(--accent-primary)] focus:outline-none"
                />
              </div>

              <select
                value={localSort}
                onChange={(e) => setLocalSort(e.target.value as LocalSort)}
                className="rounded-lg bg-[#0D1118] border border-white/[0.08] px-3 py-2 text-xs text-slate-200 focus:border-[var(--accent-primary)] focus:outline-none"
              >
                <option value="name">Nombre (A-Z)</option>
                <option value="size">Tamaño (mayor)</option>
                <option value="enabled">Activos primero</option>
              </select>
            </div>

            <div className="rounded-xl border border-dashed border-white/[0.08] bg-[#0D1118]/70 px-4 py-3 flex items-center justify-between gap-3 text-xs text-slate-400">
              <span className="inline-flex items-center gap-2">
                <Upload className="h-3.5 w-3.5 text-[var(--accent-primary)] shrink-0" />
                {activeTab === "shaders" ? (
                  <>
                    Arrastra archivos{" "}
                    <code className="text-[var(--accent-primary)]">.zip</code>{" "}
                    aquí para añadirlos a{" "}
                    <span className="text-slate-200 font-medium">Shaders</span>.
                  </>
                ) : activeTab === "resource_packs" ? (
                  <>
                    Arrastra archivos{" "}
                    <code className="text-[var(--accent-primary)]">.zip</code>{" "}
                    aquí para añadirlos a{" "}
                    <span className="text-slate-200 font-medium">
                      Resource Packs
                    </span>
                    .
                  </>
                ) : (
                  <>
                    Arrastra archivos{" "}
                    <code className="text-[var(--accent-primary)]">.jar</code> o{" "}
                    <code className="text-[var(--accent-primary)]">.zip</code>{" "}
                    aquí para importarlos (se clasifican automáticamente).
                  </>
                )}
              </span>
              <button
                type="button"
                onClick={() => fileInputRef.current?.click()}
                className="text-[var(--accent-primary)] hover:underline font-medium shrink-0"
              >
                Seleccionar archivo
              </button>
            </div>

            <div className="divide-y divide-white/[0.05] rounded-xl forge-panel overflow-hidden">
              {filteredLocalItems.length === 0 ? (
                <div className="p-8 text-center text-xs text-slate-500">
                  {localQuery.trim()
                    ? "Sin coincidencias para el filtro actual."
                    : "No hay elementos instalados todavía."}
                </div>
              ) : (
                filteredLocalItems.map((item) => {
                  const isConfirming = confirmDeleteFile === item.file_name;
                  const reqBy = item.required_by ?? [];
                  const isAdapting = adaptingPackFile === item.file_name;
                  const showGammaSuggestion =
                    Boolean(item.optifine_warning?.includes("Gamma Utils")) &&
                    profile.loader !== "vanilla" &&
                    !hasInstalledSlug(installedMods, "gamma-utils");
                  return (
                    <div
                      key={item.file_name}
                      className="flex items-center justify-between gap-3 px-4 py-3 hover:bg-white/[0.025] transition-colors"
                    >
                      <div className="min-w-0 pr-2 flex items-start gap-3">
                        <ContentThumb
                          iconUrl={item.icon_url}
                          alt={item.display_name}
                          kind={currentLocalKind}
                        />
                        <div className="min-w-0 space-y-0.5">
                          <div className="flex items-center gap-2 flex-wrap">
                            <span
                              className={`text-[13px] font-medium truncate selectable-text ${
                                item.enabled
                                  ? "text-slate-100"
                                  : "text-slate-500 line-through"
                              }`}
                            >
                              {item.display_name}
                            </span>
                            {item.version && (
                              <span className="shrink-0 rounded bg-white/[0.04] px-1.5 py-0.5 text-[10px] font-mono text-slate-400 selectable-text">
                                v{item.version}
                              </span>
                            )}
                            {item.metadata_warning && (
                              <span
                                title={item.metadata_warning}
                                className="shrink-0 inline-flex items-center gap-1 rounded bg-rose-500/15 border border-rose-500/30 px-1.5 py-0.5 text-[10px] font-medium text-rose-300 cursor-help"
                              >
                                <AlertTriangle className="h-2.5 w-2.5" />
                                Archivo dañado
                              </span>
                            )}
                            {item.optifine_warning && (
                              <span
                                title={item.optifine_warning}
                                className="shrink-0 inline-flex items-center gap-1 rounded bg-amber-500/15 border border-amber-500/30 px-1.5 py-0.5 text-[10px] font-medium text-amber-300 cursor-help"
                              >
                                <AlertTriangle className="h-2.5 w-2.5" />
                                Requiere OptiFine
                              </span>
                            )}
                            {item.pack_compat_warning && (
                              <span
                                title={item.pack_compat_warning}
                                className="shrink-0 inline-flex items-center gap-1 rounded bg-white/[0.05] border border-white/[0.09] px-1.5 py-0.5 text-[10px] font-mono text-slate-300"
                              >
                                {item.pack_compat_warning}
                              </span>
                            )}
                          </div>
                          {item.description && (
                            <p className="text-[11px] text-slate-400 line-clamp-2 selectable-text">
                              {item.description}
                            </p>
                          )}
                          {reqBy.length > 0 && (
                            <div className="flex flex-wrap items-center gap-1 pt-0.5">
                              <span className="inline-flex items-center gap-1 rounded bg-[var(--accent-soft)] border border-[var(--accent-border)] px-1.5 py-0.5 text-[10px] text-[var(--accent-primary)] selectable-text">
                                <Link2 className="h-2.5 w-2.5 shrink-0" />
                                Requerido por: {reqBy.join(", ")}
                              </span>
                            </div>
                          )}
                          <div className="flex flex-wrap items-center gap-2 pt-0.5">
                            <span className="text-[11px] font-mono text-slate-500 truncate selectable-text">
                              {item.file_name} · {formatSize(item.size_bytes)}
                              {item.mod_id ? ` · ${item.mod_id}` : ""}
                            </span>
                            {item.pack_can_adapt && (
                              <button
                                type="button"
                                disabled={isAdapting}
                                onClick={() => void handleAdaptPack(item)}
                                className="inline-flex items-center gap-1 rounded bg-white/[0.06] hover:bg-white/[0.11] disabled:opacity-45 px-2 py-0.5 text-[10px] font-medium text-[var(--accent-primary)] transition-colors"
                                title="Actualiza pack.mcmeta (creando copia .bak) para quitar el aviso rojo dentro de Minecraft"
                              >
                                <Wrench className="h-2.5 w-2.5" />
                                {isAdapting
                                  ? "Adaptando..."
                                  : `Adaptar a MC ${profile.mc_version}`}
                              </button>
                            )}
                            {showGammaSuggestion && (
                              <button
                                type="button"
                                disabled={busySlug !== null}
                                onClick={() =>
                                  void handleInstallSingle({
                                    slug: "gamma-utils",
                                    title: "Gamma Utils",
                                    description: "Fullbright para Fabric/NeoForge",
                                    icon_url: null,
                                    downloads: 0,
                                    categories: [],
                                    compatible: true,
                                    compatibility_note: null,
                                    installed: false,
                                    kind: "mod",
                                  })
                                }
                                className="inline-flex items-center gap-1 rounded bg-amber-500/15 hover:bg-amber-500/25 px-2 py-0.5 text-[10px] font-medium text-amber-200 transition-colors"
                              >
                                <Download className="h-2.5 w-2.5" />
                                Instalar Gamma Utils
                              </button>
                            )}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-2 shrink-0">
                        {isConfirming ? (
                          <div className="inline-flex items-center gap-1">
                            <button
                              type="button"
                              onClick={() =>
                                void handleDelete(item, currentLocalKind)
                              }
                              className="rounded-md bg-rose-600 hover:bg-rose-500 px-2.5 py-1 text-[11px] font-semibold text-white transition-colors"
                            >
                              Eliminar
                            </button>
                            <button
                              type="button"
                              onClick={() => setConfirmDeleteFile(null)}
                              className="rounded-md bg-white/[0.06] hover:bg-white/[0.1] px-2.5 py-1 text-[11px] text-slate-300 transition-colors"
                            >
                              Cancelar
                            </button>
                          </div>
                        ) : (
                          <button
                            type="button"
                            onClick={() => {
                              if (currentLocalKind === "mod" && reqBy.length > 0) {
                                setDepConfirm({
                                  action: "delete",
                                  item,
                                  kind: currentLocalKind,
                                });
                              } else {
                                setConfirmDeleteFile(item.file_name);
                              }
                            }}
                            title="Eliminar archivo"
                            className="p-1.5 rounded-md text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 transition-colors"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        )}

                        <button
                          type="button"
                          role="switch"
                          aria-checked={item.enabled}
                          onClick={() => {
                            if (
                              currentLocalKind === "mod" &&
                              item.enabled &&
                              reqBy.length > 0
                            ) {
                              setDepConfirm({
                                action: "disable",
                                item,
                                kind: currentLocalKind,
                              });
                            } else {
                              void handleToggle(item, currentLocalKind);
                            }
                          }}
                          className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors ${
                            item.enabled
                              ? "bg-[var(--accent-soft)] border-[var(--accent-border)]"
                              : "bg-[#07090D] border-white/[0.12]"
                          }`}
                        >
                          <span
                            className={`inline-block h-3.5 w-3.5 rounded-full transition-transform ${
                              item.enabled
                                ? "translate-x-4 bg-[var(--accent-primary)]"
                                : "translate-x-0.5 bg-slate-500"
                            }`}
                          />
                        </button>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        )}
      </div>

      {/* Modal: Modrinth Project Details */}
      {detailModal && (
        <div
          onClick={() => setDetailModal(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-2xl max-h-[82vh] flex flex-col rounded-xl forge-card overflow-hidden shadow-2xl"
          >
            <div className="px-5 py-3.5 border-b border-white/[0.06] flex items-center justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                {detailModal.data?.icon_url && (
                  <img
                    src={detailModal.data.icon_url}
                    alt={detailModal.title}
                    className="h-9 w-9 rounded-lg object-cover bg-[#07090D] border border-white/[0.06] shrink-0"
                  />
                )}
                <div className="min-w-0">
                  <h2 className="text-sm font-semibold text-white truncate selectable-text">
                    {detailModal.title}
                  </h2>
                  {detailModal.data && (
                    <p className="text-[11px] font-mono text-slate-400">
                      {formatDownloads(detailModal.data.downloads)} descargas
                      {detailModal.data.license
                        ? ` · ${detailModal.data.license}`
                        : ""}
                    </p>
                  )}
                </div>
              </div>
              <button
                type="button"
                onClick={() => setDetailModal(null)}
                className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/[0.06]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex-1 overflow-y-auto p-5 space-y-3">
              {detailModal.loading ? (
                <p className="text-xs text-slate-400">
                  Cargando descripción completa desde Modrinth...
                </p>
              ) : detailModal.error ? (
                <p className="text-xs text-rose-300">{detailModal.error}</p>
              ) : detailModal.data ? (
                <>
                  <p className="text-xs text-slate-200 leading-relaxed selectable-text">
                    {detailModal.data.description}
                  </p>
                  {detailModal.data.body && (
                    <div className="rounded-lg bg-[#07090D] border border-white/[0.06] p-4 text-xs text-slate-300 leading-relaxed whitespace-pre-wrap break-words selectable-text">
                      {detailModal.data.body}
                    </div>
                  )}
                </>
              ) : null}
            </div>

            {detailModal.data && (
              <div className="px-5 py-3 border-t border-white/[0.06] flex items-center justify-between gap-2">
                <button
                  type="button"
                  onClick={() =>
                    void invoke("open_external_url", {
                      url: detailModal.data?.project_url,
                    })
                  }
                  className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--accent-primary)] hover:underline"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                  Abrir página en Modrinth
                </button>
                <button
                  type="button"
                  onClick={() => setDetailModal(null)}
                  className="rounded-lg bg-white/[0.06] hover:bg-white/[0.1] px-3.5 py-1.5 text-xs font-medium text-slate-200"
                >
                  Cerrar
                </button>
              </div>
            )}
          </div>
        </div>
      )}

      {/* Modal: Dependency Warning when disabling/deleting required library */}
      {depConfirm && (
        <div
          onClick={() => setDepConfirm(null)}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-md rounded-xl forge-card p-5 space-y-4 shadow-2xl"
          >
            <div className="flex items-start gap-3">
              <AlertTriangle className="h-5 w-5 text-amber-400 shrink-0 mt-0.5" />
              <div className="space-y-1.5">
                <h3 className="text-sm font-semibold text-white">
                  {depConfirm.action === "delete"
                    ? `¿Eliminar ${depConfirm.item.display_name}?`
                    : `¿Desactivar ${depConfirm.item.display_name}?`}
                </h3>
                <p className="text-xs text-slate-300 leading-relaxed selectable-text">
                  Otros mods activos necesitan este archivo para funcionar:{" "}
                  <strong className="text-amber-200">
                    {(depConfirm.item.required_by ?? []).join(", ")}
                  </strong>
                  . Si continúas, podrían fallar al iniciar Minecraft.
                </p>
              </div>
            </div>
            <div className="flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={() => setDepConfirm(null)}
                className="rounded-lg bg-white/[0.06] hover:bg-white/[0.1] px-3.5 py-1.5 text-xs font-medium text-slate-200"
              >
                Cancelar
              </button>
              <button
                type="button"
                onClick={() => {
                  const target = depConfirm;
                  setDepConfirm(null);
                  if (target.action === "delete") {
                    void handleDelete(target.item, target.kind);
                  } else {
                    void handleToggle(target.item, target.kind);
                  }
                }}
                className="rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-1.5 text-xs font-semibold text-white"
              >
                {depConfirm.action === "delete"
                  ? "Eliminar de todos modos"
                  : "Desactivar de todos modos"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Modal: Cross-Instance Smart Import */}
      {crossModalOpen && (
        <div
          onClick={() => {
            if (!crossImporting) setCrossModalOpen(false);
          }}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-2xl max-h-[82vh] flex flex-col rounded-xl forge-card overflow-hidden shadow-2xl"
          >
            <div className="px-5 py-3.5 border-b border-white/[0.06] flex items-center justify-between gap-3">
              <div>
                <h2 className="text-sm font-semibold text-white">
                  Traer contenido de otra instancia
                </h2>
                <p className="text-[11px] text-slate-400">
                  Vexel descargará automáticamente la versión compatible con Minecraft {profile.mc_version}.
                </p>
              </div>
              <button
                type="button"
                disabled={crossImporting}
                onClick={() => setCrossModalOpen(false)}
                className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/[0.06] disabled:opacity-40"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="px-5 py-3 border-b border-white/[0.05] flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="text-xs text-slate-400">Instancia origen:</span>
                <select
                  value={crossSourceId}
                  disabled={crossImporting}
                  onChange={(e) => {
                    const nextId = e.target.value;
                    setCrossSourceId(nextId);
                    void loadCrossInstancePreview(nextId);
                  }}
                  className="rounded-lg bg-[#0D1118] border border-white/[0.08] px-3 py-1.5 text-xs text-white focus:border-[var(--accent-primary)] focus:outline-none"
                >
                  {otherProfiles.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name} ({p.mc_version} · {p.loader})
                    </option>
                  ))}
                </select>
              </div>
              <button
                type="button"
                disabled={crossLoading || crossImporting}
                onClick={() => {
                  const next: Record<string, boolean> = {};
                  for (const it of crossItems) {
                    if (!it.already_installed) {
                      next[`${it.kind}:${it.file_name}`] = true;
                    }
                  }
                  setCrossSelected(next);
                }}
                className="text-xs text-[var(--accent-primary)] hover:underline disabled:opacity-40"
              >
                Seleccionar nuevos
              </button>
            </div>

            <div className="flex-1 overflow-y-auto p-4 space-y-2">
              {crossLoading ? (
                <p className="py-8 text-center text-xs text-slate-400">
                  Analizando contenido de la instancia...
                </p>
              ) : crossItems.length === 0 ? (
                <p className="py-8 text-center text-xs text-slate-500">
                  Esta instancia no tiene mods, packs ni shaders instalados.
                </p>
              ) : (
                crossItems.map((it) => {
                  const key = `${it.kind}:${it.file_name}`;
                  const checked = Boolean(crossSelected[key]);
                  return (
                    <label
                      key={key}
                      className={`flex items-center justify-between gap-3 rounded-lg border px-3 py-2 text-xs transition-colors ${
                        it.already_installed
                          ? "bg-white/[0.015] border-white/[0.04] opacity-55 cursor-not-allowed"
                          : checked
                            ? "bg-[var(--accent-soft)] border-[var(--accent-border)] cursor-pointer"
                            : "bg-[#0D1118] border-white/[0.06] hover:border-white/[0.12] cursor-pointer"
                      }`}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <input
                          type="checkbox"
                          disabled={it.already_installed || crossImporting}
                          checked={checked}
                          onChange={(e) =>
                            setCrossSelected((prev) => ({
                              ...prev,
                              [key]: e.target.checked,
                            }))
                          }
                          className="accent-[var(--accent-primary)]"
                        />
                        <ContentThumb
                          iconUrl={it.icon_url}
                          alt={it.display_name}
                          kind={it.kind}
                        />
                        <div className="min-w-0">
                          <div className="font-medium text-slate-100 truncate">
                            {it.display_name}
                          </div>
                          <div className="text-[10px] font-mono text-slate-500 truncate">
                            {kindDestinationLabel(it.kind)}
                            {it.version ? ` · v${it.version}` : ""}
                          </div>
                        </div>
                      </div>
                      {it.already_installed && (
                        <span className="shrink-0 rounded bg-white/[0.06] px-2 py-0.5 text-[10px] text-slate-400">
                          Ya instalado
                        </span>
                      )}
                    </label>
                  );
                })
              )}
            </div>

            <div className="px-5 py-3 border-t border-white/[0.06] flex items-center justify-between gap-2">
              <span className="text-xs text-slate-400">
                {Object.values(crossSelected).filter(Boolean).length} seleccionados
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={crossImporting}
                  onClick={() => setCrossModalOpen(false)}
                  className="rounded-lg bg-white/[0.06] hover:bg-white/[0.1] px-3.5 py-1.5 text-xs font-medium text-slate-200 disabled:opacity-40"
                >
                  Cancelar
                </button>
                <button
                  type="button"
                  disabled={
                    crossImporting ||
                    Object.values(crossSelected).filter(Boolean).length === 0
                  }
                  onClick={() => void handleConfirmCrossImport()}
                  className="btn-accent rounded-lg px-4 py-1.5 text-xs font-semibold disabled:opacity-45"
                >
                  {crossImporting
                    ? "Importando..."
                    : `Importar a MC ${profile.mc_version}`}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
