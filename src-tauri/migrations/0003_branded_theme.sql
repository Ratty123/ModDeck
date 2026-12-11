-- Upgrade prior generic default theme installations onto the signature ModDeck theme once.
UPDATE app_settings
SET value = 'moddeck'
WHERE key = 'theme'
  AND value IN ('graphite', 'dark');
