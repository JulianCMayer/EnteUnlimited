---
name: datenbank-abfrage
description: Die Postgres-Datenbank des EnteUnlimited-Servers nur lesend abfragen und auswerten – Konten mit E-Mail, Kontingent, belegter Speicher, Dateien pro App (Photos/Locker), Wachstum. Verwenden bei „Wie viel Speicher belegt …?“, „Zeig mir die Konten“, „Datenbank auswerten“, „SQL-Abfrage“, „Statistik“, „wer nutzt wie viel“.
---

# Datenbank abfragen (nur lesen)

Schlanker Ablauf für Julian und Claude. Keine Oberfläche nötig: Claude schickt SQL per SSH an `psql` im Postgres-Container und erklärt das Ergebnis. Mehr zu Tabellen und Zugang: `.claude/gedaechtnis/10-administration.md`.

## Regeln

- **Nur lesen.** Jede Abfrage beginnt mit `set default_transaction_read_only = on;`. Ändern läuft über die Ente-CLI (zum Beispiel `set-quota.sh`), nie per SQL.
- **Inhalte sind verschlüsselt:** Dateinamen, Albennamen, Notizen. Lesbar sind Größen, Anzahlen, Zeiten, IDs.
- **E-Mails** stehen verschlüsselt in `users.encrypted_email`. Lesbar macht sie die Ente-CLI (der Server entschlüsselt sie mit `key.encryption`). Innerhalb der Familie ordnen wir so Konten zu.
- **Ergebnisse mit E-Mails** nur Julian zeigen, nicht ins Repo schreiben. Im Repo steht nur die Konto-ID (`user_id`); wer dahinter steckt, zeigt `ente admin user list --all --account home-server`.

## Grundbefehl

Vom T14s im Repo-Ordner. Die CLI liefert die Zuordnung ID → E-Mail, sie landet in einer temporären Tabelle `konten`, die nur für diese eine Abfrage existiert:

```bash
{ echo "create temp table konten(user_id bigint primary key, email text);"
  ente admin user list --all --account home-server | awk 'NR>1 && $1 ~ /^[0-9]+$/ {printf "insert into konten values (%s, '\''%s'\'');\n", $1, $2}'
  echo "set default_transaction_read_only = on;"
  cat <<'SQL'
select k.email,
       pg_size_pretty(s.storage)                      as kontingent,
       pg_size_pretty(coalesce(u.storage_consumed,0)) as belegt,
       coalesce(u.photos_file_count,0) as fotos,
       coalesce(u.locker_file_count,0) as locker,
       to_timestamp(us.creation_time/1000000)::date  as seit
from users us
left join konten k        using (user_id)
left join usage u         using (user_id)
left join subscriptions s using (user_id)
order by us.creation_time;
SQL
} | ssh ente 'cd /opt/EnteUnlimited/unlimited/server && docker compose exec -T postgres psql -U ente -d ente_db -v ON_ERROR_STOP=1 -q'
```

Für eine andere Auswertung nur den Teil zwischen `<<'SQL'` und `SQL` austauschen.

**Fehler `administrator login is too old`:** Admin-Aktionen der CLI brauchen eine frische Anmeldung. Julian meldet sich neu an (Passwort tippt er selbst):

```bash
ente account login --account home-server --app photos --host https://api.enten.download
```

Ohne CLI geht es auch, dann steht statt der E-Mail nur die `user_id` (die Spalte `email` bleibt leer).

## Wichtige Tabellen

| Tabelle | Was drin steht |
| --- | --- |
| `users` | `user_id`, `creation_time` (Mikrosekunden), `encrypted_email`, `email_hash` |
| `usage` | `storage_consumed` (Bytes), `photos_file_count`, `locker_file_count` |
| `subscriptions` | `storage` (Kontingent in Bytes), `expiry_time` |
| `files` | `file_id`, `owner_id`, `app`, `updation_time`, `info` (Größen) |
| `collections` | Alben und Locker-Sammlungen: `owner_id`, `type`, `app`, `is_deleted` |
| `tokens` | Anmeldungen und Geräte |

Zeiten sind Mikrosekunden seit 1970: `to_timestamp(spalte/1000000)`.

## Beispiel-Fragen

- Speicher und Dateien pro Konto: der Grundbefehl oben.
- Gesamtbelegung gegen den Bucket-Grundpreis (1 TB inklusive): `select pg_size_pretty(sum(storage_consumed)) from usage;`
- Dateien pro App und Monat: `select app, date_trunc('month', to_timestamp(updation_time/1000000)) as monat, count(*) from files group by 1,2 order by 2,1;`
- Summe aller Kontingente (verteilter Speicher): `select pg_size_pretty(sum(storage)) from subscriptions;`
