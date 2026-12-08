ALTER TABLE users
    ADD COLUMN avatar_key TEXT NOT NULL DEFAULT 'emerald',
    ADD COLUMN locale TEXT NOT NULL DEFAULT 'uk',
    ADD COLUMN theme TEXT NOT NULL DEFAULT 'system';

ALTER TABLE users
    ADD CONSTRAINT users_avatar_key_check
        CHECK (avatar_key IN ('emerald', 'ocean', 'violet', 'amber', 'rose', 'slate')),
    ADD CONSTRAINT users_locale_check
        CHECK (locale IN ('uk', 'en', 'ru')),
    ADD CONSTRAINT users_theme_check
        CHECK (theme IN ('dark', 'light', 'system'));
