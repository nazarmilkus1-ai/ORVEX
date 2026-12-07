ALTER TABLE servers
    ADD COLUMN version BIGINT NOT NULL DEFAULT 0;

ALTER TABLE servers
    ADD CONSTRAINT servers_version_non_negative CHECK (version >= 0);
