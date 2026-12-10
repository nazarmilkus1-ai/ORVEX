ALTER TABLE server_commands
    ADD COLUMN result_output TEXT,
    ADD COLUMN output_truncated BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE server_commands
    ADD CONSTRAINT server_commands_result_output_size_check
    CHECK (result_output IS NULL OR octet_length(result_output) <= 8192);
