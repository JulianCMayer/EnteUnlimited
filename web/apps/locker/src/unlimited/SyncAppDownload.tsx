import { ComputerIcon } from "@hugeicons/core-free-icons";
import ChevronRightIcon from "@mui/icons-material/ChevronRight";
import {
    Button,
    Dialog,
    DialogActions,
    DialogContent,
    DialogTitle,
    Stack,
    Typography,
} from "@mui/material";
import i18n, { t } from "i18next";
import React, { useState } from "react";
import { LockerSidebarCardButton } from "../components/sidebar/LockerSidebarCardButton";

/** Liegt auf unserem Server, Caddy liefert es aus (EnteOps, `server/caddy`). */
const downloadPath = "/downloads/ente-locker-sync_amd64.deb";

const strings = () =>
    i18n.language.startsWith("de")
        ? {
              title: "Sync-App für Linux",
              intro: "Gleicht einen Ordner auf deinem Rechner mit Locker ab, in beide Richtungen. Für Linux Mint 21 oder neuer und Ubuntu 22.04 oder neuer (64 Bit).",
              steps: [
                  "Datei herunterladen.",
                  "Im Download-Ordner doppelt anklicken und „Installieren“ wählen.",
                  "Im Startmenü „Locker-Sync“ öffnen und mit deinem Konto anmelden. Der Server ist schon eingetragen.",
                  "Einen Ordner wählen und „Abgleichen“ anklicken.",
              ],
              terminal: "Oder im Terminal, im Download-Ordner:",
              download: "Herunterladen",
          }
        : {
              title: "Sync app for Linux",
              intro: "Syncs a folder on your computer with Locker, in both directions. For Linux Mint 21 or newer and Ubuntu 22.04 or newer (64-bit). The app itself is in German.",
              steps: [
                  "Download the file.",
                  "Double-click it in your downloads folder and choose “Install”.",
                  "Open “Locker-Sync” from the start menu and sign in with your account. The server is already filled in.",
                  "Choose a folder and click “Abgleichen” (sync).",
              ],
              terminal: "Or in a terminal, inside the downloads folder:",
              download: "Download",
          };

/** Knopf unten in der Seitenleiste mit Anleitung und Download der Sync-App. */
export const SyncAppDownload: React.FC = () => {
    const [open, setOpen] = useState(false);
    const s = strings();

    return (
        <>
            <LockerSidebarCardButton
                icon={ComputerIcon}
                label={s.title}
                endIcon={<ChevronRightIcon />}
                onClick={() => setOpen(true)}
            />
            <Dialog
                open={open}
                onClose={() => setOpen(false)}
                fullWidth
                maxWidth="xs"
            >
                <DialogTitle>{s.title}</DialogTitle>
                <DialogContent>
                    <Stack sx={{ gap: 2 }}>
                        <Typography>{s.intro}</Typography>
                        <Stack component="ol" sx={{ gap: 1, m: 0, pl: 3 }}>
                            {s.steps.map((step) => (
                                <Typography component="li" key={step}>
                                    {step}
                                </Typography>
                            ))}
                        </Stack>
                        <Typography variant="small" color="text.muted">
                            {s.terminal}
                            <br />
                            <code>
                                sudo apt install ./ente-locker-sync_amd64.deb
                            </code>
                        </Typography>
                    </Stack>
                </DialogContent>
                <DialogActions sx={{ p: 2 }}>
                    <Button color="secondary" onClick={() => setOpen(false)}>
                        {t("close")}
                    </Button>
                    <Button
                        variant="contained"
                        color="accent"
                        href={downloadPath}
                        download
                    >
                        {s.download}
                    </Button>
                </DialogActions>
            </Dialog>
        </>
    );
};
