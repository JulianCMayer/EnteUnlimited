import { loadLockerFile } from "@/services/download";
import { getItemTitle, hasDownloadableObject, type LockerItem } from "@/types";
import { useEffect, useState } from "react";
import { itemSize } from "./folder-sort";

export type PreviewKind = "image" | "pdf" | "text";

const maxPreviewBytes = 30 * 1024 * 1024;

/*
 * The content type comes from this list, never from the file, so that a shared
 * file cannot run as a page of this site. SVG and HTML are left out on purpose.
 */
const types: Record<string, [PreviewKind, string]> = {
    png: ["image", "image/png"],
    jpg: ["image", "image/jpeg"],
    jpeg: ["image", "image/jpeg"],
    gif: ["image", "image/gif"],
    webp: ["image", "image/webp"],
    pdf: ["pdf", "application/pdf"],
    txt: ["text", "text/plain"],
    md: ["text", "text/plain"],
    csv: ["text", "text/plain"],
    log: ["text", "text/plain"],
    json: ["text", "text/plain"],
};

export const previewType = (fileName: string) =>
    types[fileName.slice(fileName.lastIndexOf(".") + 1).toLowerCase()];

export const canPreview = (item: LockerItem) =>
    item.type === "file" &&
    hasDownloadableObject(item) &&
    !!previewType(getItemTitle(item)) &&
    (itemSize(item) ?? 0) <= maxPreviewBytes;

export type Preview =
    | { state: "loading" }
    | { state: "failed" }
    | { state: "ready"; kind: "image"; url: string }
    | { state: "ready"; kind: "pdf"; url: string }
    | { state: "ready"; kind: "text"; text: string };

/** Fetches and decrypts a file for showing it, if it is of a showable kind. */
export const useFilePreview = (item: LockerItem | undefined) => {
    const [preview, setPreview] = useState<{ id: number; value: Preview }>();
    const id = item && canPreview(item) ? item.id : undefined;
    const name = id === undefined ? undefined : getItemTitle(item!);

    useEffect(() => {
        if (id === undefined || name === undefined) return;
        let stale = false;
        let url: string | undefined;
        const show = (value: Preview) => {
            if (!stale) setPreview({ id, value });
        };
        show({ state: "loading" });
        const load = async () => {
            const [kind, type] = previewType(name)!;
            const blob = await loadLockerFile(id);
            if (stale) return;
            if (kind === "text") {
                const text = await blob.slice(0, 100_000).text();
                show({ state: "ready", kind, text });
            } else {
                url = URL.createObjectURL(new Blob([blob], { type }));
                show({ state: "ready", kind, url });
            }
        };
        // Arrow keys move through a list quickly; only fetch what stays.
        const timer = window.setTimeout(
            () => void load().catch(() => show({ state: "failed" })),
            250,
        );
        return () => {
            stale = true;
            window.clearTimeout(timer);
            if (url) URL.revokeObjectURL(url);
        };
    }, [id, name]);

    if (id === undefined) return undefined;
    return preview?.id === id ? preview.value : { state: "loading" as const };
};
