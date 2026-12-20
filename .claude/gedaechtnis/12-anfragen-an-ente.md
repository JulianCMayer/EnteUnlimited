# Anfragen an das Ente-Team

Dinge, die wir mit Ente klären oder als Feature-Wunsch einreichen wollen. **Julian reicht selbst ein** (eigenes Konto, nicht aus dieser Sitzung). Status hier pflegen.

## 1. Locker-Handy-App: Dateigrenze vom Server übernehmen

- **Status:** per Mail an den Ente-Support geschickt (20.12.2026, von Julian freigegeben): Gibt es Pläne dafür, und wäre ein Pull Request willkommen? **Antwort steht aus.** Vor einem PR die Antwort abwarten (Ente will Änderungen vorher absprechen, siehe `CONTRIBUTING.md`). Verwandt: Julians GitHub-Diskussion zu konfigurierbaren Server-Grenzen, https://github.com/ente/ente/discussions/15483 (am 20.12.2026 noch ohne Antwort).
- **Wo:** GitHub `ente-io/ente` (Issue oder Discussion), alternativ Mail an das Ente-Team.
- **Problem:** Die Locker-Handy-App hat die Dateigrenze fest eingebaut (`mobile/packages/accounts/lib/models/user_details.dart`: `_lockerFileLimitFree = 100`, `_lockerFileLimitPaid = 1000`; bei eigenem Server mindestens 1000 in `mobile/apps/locker/lib/services/files/upload/file_upload_service.dart` und `ui/components/usage_card_widget.dart`). Sie zeigt „x von 1000“ und sperrt Uploads, egal was der Server erlaubt.
- **Argument:** Der Server liefert die Grenze schon: `GET /users/locker-usage` gibt `fileLimit` zurück, und die **Locker-Web-App** nutzt diesen Wert bereits (`web/apps/locker/src/services/user-details.ts`). Die Handy-App müsste nur dasselbe tun. Das hilft allen, die Ente selbst betreiben, und hält auch für ente.com die Grenzen an einer Stelle.

### Entwurf (Englisch)

> **Title:** Locker mobile: use `fileLimit` from `/users/locker-usage` instead of hardcoded limits
>
> Hi Ente team, thank you for Locker! I self-host museum for my family. The Locker web app already reads the file limit from `GET /users/locker-usage` (`fileLimit`), but the mobile app uses hardcoded values (`_lockerFileLimitFree = 100`, `_lockerFileLimitPaid = 1000` in `mobile/packages/accounts/lib/models/user_details.dart`, raised to at least 1000 for custom endpoints). So on a self-hosted server whose limit is higher, the mobile app shows "x of 1000" and blocks uploads at 1000, while the web app allows more.
>
> Would you consider having the mobile app use the server's `fileLimit` (falling back to the current constants if it is missing)? That would keep both apps consistent and let self-hosters configure the limit in one place. Happy to test or help with a PR.

## Weitere Ideen (noch nicht ausgearbeitet)

- Offizielles Familien-/Community-Angebot für deutschsprachige Familien (steht schon als Einladung auf der Infoseite).
