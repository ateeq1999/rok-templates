DROP INDEX IF EXISTS "api_keys_user_id_active_idx";
DROP INDEX IF EXISTS "api_keys_key_hash_key";
ALTER TABLE "api_keys" DROP CONSTRAINT "api_keys_user_id_fkey";
DROP TABLE "api_keys";
DROP TYPE "api_key_scope";
