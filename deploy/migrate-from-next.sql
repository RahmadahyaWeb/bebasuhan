-- Salin data dari database Next lama (`janjiyan`) ke database Rust. Lihat docs/migrasi-produksi.md (A2).
--
-- Syarat:
--   * Database tujuan baru dibuat dan sudah `./janjiyan migrate --force` (kosong, selain tabel migrations).
--   * User MySQL: hak penuh di database tujuan, hanya SELECT di `janjiyan`. Script ini tidak menulis ke `janjiyan`.
-- Jalankan (database tujuan dipilih lewat argumen mysql):
--   mysql --default-character-set=utf8mb4 janjiyan_rust < deploy/migrate-from-next.sql
-- Latihan lokal dengan nama sumber lain:
--   sed 's/`janjiyan`\./`janjiyan_next_copy`./g' deploy/migrate-from-next.sql | mysql janjiyan_rust_rehearsal
-- Gagal di tengah jalan: drop + create database tujuan, migrate --force, ulangi. Jangan jalankan dua kali.
--
-- Teks template WA: nama produk lama "Janjiyan" diganti "Bebasuhan" saat disalin (sumber tidak diubah).
-- Bagian per tabel dibuat otomatis dari skema Next vs Rust (kolom yang sama, id dipertahankan).
-- Kolom user: id UUID Next -> id bigint Rust lewat tmp_user_map (cocok per email).

-- Kolom `timestamp` Next dikonversi dari zona sesi saat dibaca; UTC supaya jam tidak bergeser masuk datetime(6)...
SET time_zone = '+00:00';
SET NAMES utf8mb4;

-- Berhenti dengan error (mysql keluar non-zero) bila tujuan sudah berisi data...
CREATE TEMPORARY TABLE migrasi_guard (n bigint, CONSTRAINT tujuan_harus_kosong CHECK (n = 0));
INSERT INTO migrasi_guard SELECT COUNT(*) FROM users;
INSERT INTO migrasi_guard SELECT COUNT(*) FROM shops;

SET FOREIGN_KEY_CHECKS = 0;

-- users dari Better Auth `user`. Password lama (scrypt) tidak dibawa: masuk lewat Google atau "Lupa password" (A3).
INSERT INTO users (name, email, email_verified_at, password, remember_token, created_at, updated_at, is_admin, provider, provider_id)
SELECT u.name,
       LOWER(u.email),
       IF(u.email_verified = 1, u.created_at, NULL),
       NULL,
       NULL,
       u.created_at,
       u.updated_at,
       EXISTS (SELECT 1 FROM `janjiyan`.`platform_admins` pa WHERE pa.user_id = u.id),
       IF(g.account_id IS NULL, NULL, 'google'),
       g.account_id
FROM `janjiyan`.`user` u
LEFT JOIN (
    SELECT user_id, MIN(account_id) AS account_id
    FROM `janjiyan`.`account`
    WHERE provider_id = 'google'
    GROUP BY user_id
) g ON g.user_id = u.id
ORDER BY u.created_at, u.id;

-- CTAS menyalin collation kolom sumber, jadi join ke kolom user Next tidak bentrok collation...
DROP TABLE IF EXISTS tmp_user_map;
CREATE TABLE tmp_user_map AS
SELECT u.id AS old_id, r.id AS new_id
FROM `janjiyan`.`user` u
JOIN users r ON r.email = LOWER(u.email) COLLATE utf8mb4_unicode_ci;
ALTER TABLE tmp_user_map ADD PRIMARY KEY (old_id);

-- Tabel domain, induk dulu.
INSERT INTO `platform_settings` (`id`, `active_wa_slot`, `primary_wa_number`, `backup_wa_number`, `wa_device_status`, `wa_last_checked_at`, `wa_failover_at`, `hourly_limit`, `daily_limit`, `updated_at`)
SELECT s.`id`,
       s.`active_wa_slot`,
       s.`primary_wa_number`,
       s.`backup_wa_number`,
       s.`wa_device_status`,
       s.`wa_last_checked_at`,
       s.`wa_failover_at`,
       s.`hourly_limit`,
       s.`daily_limit`,
       s.`updated_at`
FROM `janjiyan`.`platform_settings` s;

INSERT INTO `platform_wa_templates` (`id`, `event`, `template`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`event`,
       REPLACE(s.`template`, 'Janjiyan', 'Bebasuhan'),
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`platform_wa_templates` s;

INSERT INTO `shops` (`id`, `slug`, `name`, `accent_color`, `timezone`, `opening_hours`, `qris_static`, `maps_url`, `google_place_id`, `owner_wa_code`, `owner_wa_code_expires_at`, `owner_wa_phone`, `description`, `logo`, `banner`, `instagram`, `tiktok`, `order_prefix`, `plan`, `pro_until`, `pro_period`, `pro_notice7_for`, `pro_notice1_for`, `suspended_at`, `suspend_reason`, `warranty_days`, `pickup_reminder_days`, `storage_fee_start_days`, `storage_fee_per_day`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`slug`,
       s.`name`,
       s.`accent_color`,
       s.`timezone`,
       s.`opening_hours`,
       s.`qris_static`,
       s.`maps_url`,
       s.`google_place_id`,
       s.`owner_wa_code`,
       s.`owner_wa_code_expires_at`,
       s.`owner_wa_phone`,
       s.`description`,
       s.`logo`,
       s.`banner`,
       s.`instagram`,
       s.`tiktok`,
       s.`order_prefix`,
       s.`plan`,
       s.`pro_until`,
       s.`pro_period`,
       s.`pro_notice7_for`,
       s.`pro_notice1_for`,
       s.`suspended_at`,
       s.`suspend_reason`,
       s.`warranty_days`,
       s.`pickup_reminder_days`,
       s.`storage_fee_start_days`,
       s.`storage_fee_per_day`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`shops` s;

INSERT INTO `webhook_logs` (`id`, `provider`, `event_id`, `payload`, `processed_at`, `status`, `error`, `created_at`)
SELECT s.`id`,
       s.`provider`,
       s.`event_id`,
       s.`payload`,
       s.`processed_at`,
       s.`status`,
       s.`error`,
       s.`created_at`
FROM `janjiyan`.`webhook_logs` s;

INSERT INTO `audit_logs` (`id`, `shop_id`, `actor_user_id`, `action`, `target_type`, `target_id`, `meta`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       m_actor_user_id.new_id,
       s.`action`,
       s.`target_type`,
       s.`target_id`,
       s.`meta`,
       s.`created_at`
FROM `janjiyan`.`audit_logs` s
LEFT JOIN tmp_user_map m_actor_user_id ON m_actor_user_id.old_id = s.`actor_user_id`;

INSERT INTO `branches` (`id`, `shop_id`, `name`, `address`, `whatsapp`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`name`,
       s.`address`,
       s.`whatsapp`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`branches` s;

INSERT INTO `customers` (`id`, `shop_id`, `name`, `phone`, `note`, `anonymized_at`, `birth_date`, `promo_opt_out`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`name`,
       s.`phone`,
       s.`note`,
       s.`anonymized_at`,
       s.`birth_date`,
       s.`promo_opt_out`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`customers` s;

INSERT INTO `gallery_photos` (`id`, `shop_id`, `before_photo`, `after_photo`, `caption`, `sort_order`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`before_photo`,
       s.`after_photo`,
       s.`caption`,
       s.`sort_order`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`gallery_photos` s;

INSERT INTO `loyalty_programs` (`id`, `shop_id`, `active`, `mode`, `target_stamps`, `after_full_mode`, `card_title`, `card_bg_color`, `card_accent_color`, `card_columns`, `stamp_icon`, `card_note`, `reward_type`, `reward_value`, `reward_label`, `valid_days`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`active`,
       s.`mode`,
       s.`target_stamps`,
       s.`after_full_mode`,
       s.`card_title`,
       s.`card_bg_color`,
       s.`card_accent_color`,
       s.`card_columns`,
       s.`stamp_icon`,
       s.`card_note`,
       s.`reward_type`,
       s.`reward_value`,
       s.`reward_label`,
       s.`valid_days`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`loyalty_programs` s;

INSERT INTO `pickup_zones` (`id`, `shop_id`, `name`, `fee`, `active`, `sort_order`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`name`,
       s.`fee`,
       s.`active`,
       s.`sort_order`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`pickup_zones` s;

INSERT INTO `services` (`id`, `shop_id`, `name`, `price`, `est_days`, `photo`, `active`, `sort_order`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`name`,
       s.`price`,
       s.`est_days`,
       s.`photo`,
       s.`active`,
       s.`sort_order`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`services` s;

INSERT INTO `shop_photos` (`id`, `shop_id`, `photo`, `caption`, `sort_order`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`photo`,
       s.`caption`,
       s.`sort_order`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`shop_photos` s;

INSERT INTO `shop_wa_templates` (`id`, `shop_id`, `event`, `template`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`event`,
       REPLACE(s.`template`, 'Janjiyan', 'Bebasuhan'),
       s.`updated_at`
FROM `janjiyan`.`shop_wa_templates` s;

INSERT INTO `status_stages` (`id`, `shop_id`, `stage_key`, `label`, `active`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`stage_key`,
       s.`label`,
       s.`active`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`status_stages` s;

INSERT INTO `subscription_payments` (`id`, `shop_id`, `number`, `period`, `branch_count`, `unit_price`, `total`, `status`, `proof_path`, `proof_uploaded_at`, `reject_reason`, `expires_at`, `created_by`, `verified_by`, `verified_at`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`number`,
       s.`period`,
       s.`branch_count`,
       s.`unit_price`,
       s.`total`,
       s.`status`,
       s.`proof_path`,
       s.`proof_uploaded_at`,
       s.`reject_reason`,
       s.`expires_at`,
       m_created_by.new_id,
       m_verified_by.new_id,
       s.`verified_at`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`subscription_payments` s
LEFT JOIN tmp_user_map m_created_by ON m_created_by.old_id = s.`created_by`
LEFT JOIN tmp_user_map m_verified_by ON m_verified_by.old_id = s.`verified_by`;

INSERT INTO `customer_tags` (`id`, `shop_id`, `customer_id`, `tag`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`customer_id`,
       s.`tag`,
       s.`created_at`
FROM `janjiyan`.`customer_tags` s;

INSERT INTO `expenses` (`id`, `shop_id`, `branch_id`, `category`, `amount`, `expense_date`, `note`, `created_by`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`branch_id`,
       s.`category`,
       s.`amount`,
       s.`expense_date`,
       s.`note`,
       m_created_by.new_id,
       s.`created_at`
FROM `janjiyan`.`expenses` s
LEFT JOIN tmp_user_map m_created_by ON m_created_by.old_id = s.`created_by`;

INSERT INTO `loyalty_milestones` (`id`, `shop_id`, `stamp_number`, `badge_text`, `reward_type`, `reward_value`, `reward_service_id`, `reward_label`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`stamp_number`,
       s.`badge_text`,
       s.`reward_type`,
       s.`reward_value`,
       s.`reward_service_id`,
       s.`reward_label`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`loyalty_milestones` s;

INSERT INTO `orders` (`id`, `shop_id`, `branch_id`, `customer_id`, `code`, `track_token`, `source`, `status`, `pay_status`, `paid_at`, `delivery`, `pickup_address`, `pickup_zone_id`, `pickup_zone_name`, `pickup_date`, `pickup_slot`, `customer_note`, `subtotal`, `pickup_fee`, `storage_fee`, `total`, `price_note`, `est_days`, `est_ready_date`, `ready_at`, `pickup_reminders_sent`, `completed_at`, `parent_order_id`, `voucher_id`, `voucher_code`, `discount`, `created_by`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`branch_id`,
       s.`customer_id`,
       s.`code`,
       s.`track_token`,
       s.`source`,
       s.`status`,
       s.`pay_status`,
       s.`paid_at`,
       s.`delivery`,
       s.`pickup_address`,
       s.`pickup_zone_id`,
       s.`pickup_zone_name`,
       s.`pickup_date`,
       s.`pickup_slot`,
       s.`customer_note`,
       s.`subtotal`,
       s.`pickup_fee`,
       s.`storage_fee`,
       s.`total`,
       s.`price_note`,
       s.`est_days`,
       s.`est_ready_date`,
       s.`ready_at`,
       s.`pickup_reminders_sent`,
       s.`completed_at`,
       s.`parent_order_id`,
       s.`voucher_id`,
       s.`voucher_code`,
       s.`discount`,
       m_created_by.new_id,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`orders` s
LEFT JOIN tmp_user_map m_created_by ON m_created_by.old_id = s.`created_by`;

INSERT INTO `shop_members` (`id`, `shop_id`, `user_id`, `role`, `branch_id`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       m_user_id.new_id,
       s.`role`,
       s.`branch_id`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`shop_members` s
LEFT JOIN tmp_user_map m_user_id ON m_user_id.old_id = s.`user_id`;

INSERT INTO `staff_invitations` (`id`, `shop_id`, `branch_id`, `email`, `token`, `invited_by`, `expires_at`, `accepted_at`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`branch_id`,
       s.`email`,
       s.`token`,
       m_invited_by.new_id,
       s.`expires_at`,
       s.`accepted_at`,
       s.`created_at`
FROM `janjiyan`.`staff_invitations` s
LEFT JOIN tmp_user_map m_invited_by ON m_invited_by.old_id = s.`invited_by`;

INSERT INTO `standee_requests` (`id`, `shop_id`, `branch_id`, `recipient_name`, `phone`, `address`, `quantity`, `free_quantity`, `status`, `admin_note`, `created_by`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`branch_id`,
       s.`recipient_name`,
       s.`phone`,
       s.`address`,
       s.`quantity`,
       s.`free_quantity`,
       s.`status`,
       s.`admin_note`,
       m_created_by.new_id,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`standee_requests` s
LEFT JOIN tmp_user_map m_created_by ON m_created_by.old_id = s.`created_by`;

INSERT INTO `usage_counters` (`id`, `shop_id`, `branch_id`, `period`, `n`)
SELECT s.`id`,
       s.`shop_id`,
       s.`branch_id`,
       s.`period`,
       s.`n`
FROM `janjiyan`.`usage_counters` s;

INSERT INTO `vouchers` (`id`, `shop_id`, `code`, `type`, `value`, `min_spend`, `max_uses`, `max_uses_per_customer`, `starts_at`, `expires_at`, `segment`, `customer_id`, `label`, `active`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`code`,
       s.`type`,
       s.`value`,
       s.`min_spend`,
       s.`max_uses`,
       s.`max_uses_per_customer`,
       s.`starts_at`,
       s.`expires_at`,
       s.`segment`,
       s.`customer_id`,
       s.`label`,
       s.`active`,
       s.`created_at`,
       s.`created_at`
FROM `janjiyan`.`vouchers` s;

INSERT INTO `campaigns` (`id`, `shop_id`, `name`, `kind`, `target_segment`, `target_tag`, `message_template`, `voucher_id`, `trigger_days`, `active`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`name`,
       s.`kind`,
       s.`target_segment`,
       s.`target_tag`,
       s.`message_template`,
       s.`voucher_id`,
       s.`trigger_days`,
       s.`active`,
       s.`created_at`
FROM `janjiyan`.`campaigns` s;

INSERT INTO `loyalty_stamps` (`id`, `shop_id`, `customer_id`, `order_id`, `stamps_delta`, `reward_voucher_id`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`customer_id`,
       s.`order_id`,
       s.`stamps_delta`,
       s.`reward_voucher_id`,
       s.`created_at`
FROM `janjiyan`.`loyalty_stamps` s;

INSERT INTO `order_items` (`id`, `shop_id`, `order_id`, `pair_no`, `services`, `price`, `condition_note`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`order_id`,
       s.`pair_no`,
       CAST(REPLACE(REPLACE(s.`services`, '"serviceId":', '"service_id":'), '"estDays":', '"est_days":') AS JSON),
       s.`price`,
       s.`condition_note`,
       s.`created_at`,
       s.`updated_at`
FROM `janjiyan`.`order_items` s;

INSERT INTO `order_status_logs` (`id`, `shop_id`, `order_id`, `from_status`, `to_status`, `note`, `user_id`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`order_id`,
       s.`from_status`,
       s.`to_status`,
       s.`note`,
       m_user_id.new_id,
       s.`created_at`
FROM `janjiyan`.`order_status_logs` s
LEFT JOIN tmp_user_map m_user_id ON m_user_id.old_id = s.`user_id`;

INSERT INTO `payment_proofs` (`id`, `shop_id`, `order_id`, `path`, `status`, `reject_reason`, `verified_by`, `verified_at`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`order_id`,
       s.`path`,
       s.`status`,
       s.`reject_reason`,
       m_verified_by.new_id,
       s.`verified_at`,
       s.`created_at`
FROM `janjiyan`.`payment_proofs` s
LEFT JOIN tmp_user_map m_verified_by ON m_verified_by.old_id = s.`verified_by`;

INSERT INTO `reviews` (`id`, `shop_id`, `order_id`, `customer_id`, `rating`, `comment`, `hidden`, `created_at`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`order_id`,
       s.`customer_id`,
       s.`rating`,
       s.`comment`,
       s.`hidden`,
       s.`created_at`,
       s.`created_at`
FROM `janjiyan`.`reviews` s;

INSERT INTO `voucher_redemptions` (`id`, `shop_id`, `voucher_id`, `order_id`, `customer_id`, `discount`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`voucher_id`,
       s.`order_id`,
       s.`customer_id`,
       s.`discount`,
       s.`created_at`
FROM `janjiyan`.`voucher_redemptions` s;

INSERT INTO `wa_messages` (`id`, `shop_id`, `order_id`, `to_phone`, `body`, `kind`, `status`, `attempts`, `next_retry_at`, `last_error`, `provider_id`, `sent_at`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`order_id`,
       s.`to_phone`,
       s.`body`,
       s.`kind`,
       s.`status`,
       s.`attempts`,
       s.`next_retry_at`,
       s.`last_error`,
       s.`provider_id`,
       s.`sent_at`,
       s.`created_at`
FROM `janjiyan`.`wa_messages` s;

INSERT INTO `wa_optins` (`id`, `shop_id`, `phone`, `status`, `source_order_id`, `updated_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`phone`,
       s.`status`,
       s.`source_order_id`,
       s.`updated_at`
FROM `janjiyan`.`wa_optins` s;

INSERT INTO `campaign_queue` (`id`, `shop_id`, `campaign_id`, `customer_id`, `message`, `status`, `dedupe_key`, `sent_at`, `sent_by`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`campaign_id`,
       s.`customer_id`,
       s.`message`,
       s.`status`,
       s.`dedupe_key`,
       s.`sent_at`,
       m_sent_by.new_id,
       s.`created_at`
FROM `janjiyan`.`campaign_queue` s
LEFT JOIN tmp_user_map m_sent_by ON m_sent_by.old_id = s.`sent_by`;

INSERT INTO `loyalty_stamp_rewards` (`id`, `shop_id`, `stamp_id`, `stamp_number`, `voucher_id`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`stamp_id`,
       s.`stamp_number`,
       s.`voucher_id`,
       s.`created_at`
FROM `janjiyan`.`loyalty_stamp_rewards` s;

INSERT INTO `order_photos` (`id`, `shop_id`, `order_id`, `item_id`, `kind`, `path`, `share_allowed`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`order_id`,
       s.`item_id`,
       s.`kind`,
       s.`path`,
       s.`share_allowed`,
       s.`created_at`
FROM `janjiyan`.`order_photos` s;

INSERT INTO `warranty_claims` (`id`, `shop_id`, `source_order_id`, `warranty_order_id`, `item_id`, `reason`, `photo_path`, `status`, `created_at`)
SELECT s.`id`,
       s.`shop_id`,
       s.`source_order_id`,
       s.`warranty_order_id`,
       s.`item_id`,
       s.`reason`,
       s.`photo_path`,
       s.`status`,
       s.`created_at`
FROM `janjiyan`.`warranty_claims` s;

SET FOREIGN_KEY_CHECKS = 1;

-- Cek A2.8: jumlah baris, total order, dan kolom user yang hilang saat dipetakan.
CREATE TEMPORARY TABLE migrasi_cek_baris AS
SELECT 'users' AS tabel, (SELECT COUNT(*) FROM `janjiyan`.`user`) AS sumber, (SELECT COUNT(*) FROM users) AS tujuan
UNION ALL SELECT 'platform_settings', (SELECT COUNT(*) FROM `janjiyan`.`platform_settings`), (SELECT COUNT(*) FROM `platform_settings`)
UNION ALL SELECT 'platform_wa_templates', (SELECT COUNT(*) FROM `janjiyan`.`platform_wa_templates`), (SELECT COUNT(*) FROM `platform_wa_templates`)
UNION ALL SELECT 'shops', (SELECT COUNT(*) FROM `janjiyan`.`shops`), (SELECT COUNT(*) FROM `shops`)
UNION ALL SELECT 'webhook_logs', (SELECT COUNT(*) FROM `janjiyan`.`webhook_logs`), (SELECT COUNT(*) FROM `webhook_logs`)
UNION ALL SELECT 'audit_logs', (SELECT COUNT(*) FROM `janjiyan`.`audit_logs`), (SELECT COUNT(*) FROM `audit_logs`)
UNION ALL SELECT 'branches', (SELECT COUNT(*) FROM `janjiyan`.`branches`), (SELECT COUNT(*) FROM `branches`)
UNION ALL SELECT 'customers', (SELECT COUNT(*) FROM `janjiyan`.`customers`), (SELECT COUNT(*) FROM `customers`)
UNION ALL SELECT 'gallery_photos', (SELECT COUNT(*) FROM `janjiyan`.`gallery_photos`), (SELECT COUNT(*) FROM `gallery_photos`)
UNION ALL SELECT 'loyalty_programs', (SELECT COUNT(*) FROM `janjiyan`.`loyalty_programs`), (SELECT COUNT(*) FROM `loyalty_programs`)
UNION ALL SELECT 'pickup_zones', (SELECT COUNT(*) FROM `janjiyan`.`pickup_zones`), (SELECT COUNT(*) FROM `pickup_zones`)
UNION ALL SELECT 'services', (SELECT COUNT(*) FROM `janjiyan`.`services`), (SELECT COUNT(*) FROM `services`)
UNION ALL SELECT 'shop_photos', (SELECT COUNT(*) FROM `janjiyan`.`shop_photos`), (SELECT COUNT(*) FROM `shop_photos`)
UNION ALL SELECT 'shop_wa_templates', (SELECT COUNT(*) FROM `janjiyan`.`shop_wa_templates`), (SELECT COUNT(*) FROM `shop_wa_templates`)
UNION ALL SELECT 'status_stages', (SELECT COUNT(*) FROM `janjiyan`.`status_stages`), (SELECT COUNT(*) FROM `status_stages`)
UNION ALL SELECT 'subscription_payments', (SELECT COUNT(*) FROM `janjiyan`.`subscription_payments`), (SELECT COUNT(*) FROM `subscription_payments`)
UNION ALL SELECT 'customer_tags', (SELECT COUNT(*) FROM `janjiyan`.`customer_tags`), (SELECT COUNT(*) FROM `customer_tags`)
UNION ALL SELECT 'expenses', (SELECT COUNT(*) FROM `janjiyan`.`expenses`), (SELECT COUNT(*) FROM `expenses`)
UNION ALL SELECT 'loyalty_milestones', (SELECT COUNT(*) FROM `janjiyan`.`loyalty_milestones`), (SELECT COUNT(*) FROM `loyalty_milestones`)
UNION ALL SELECT 'orders', (SELECT COUNT(*) FROM `janjiyan`.`orders`), (SELECT COUNT(*) FROM `orders`)
UNION ALL SELECT 'shop_members', (SELECT COUNT(*) FROM `janjiyan`.`shop_members`), (SELECT COUNT(*) FROM `shop_members`)
UNION ALL SELECT 'staff_invitations', (SELECT COUNT(*) FROM `janjiyan`.`staff_invitations`), (SELECT COUNT(*) FROM `staff_invitations`)
UNION ALL SELECT 'standee_requests', (SELECT COUNT(*) FROM `janjiyan`.`standee_requests`), (SELECT COUNT(*) FROM `standee_requests`)
UNION ALL SELECT 'usage_counters', (SELECT COUNT(*) FROM `janjiyan`.`usage_counters`), (SELECT COUNT(*) FROM `usage_counters`)
UNION ALL SELECT 'vouchers', (SELECT COUNT(*) FROM `janjiyan`.`vouchers`), (SELECT COUNT(*) FROM `vouchers`)
UNION ALL SELECT 'campaigns', (SELECT COUNT(*) FROM `janjiyan`.`campaigns`), (SELECT COUNT(*) FROM `campaigns`)
UNION ALL SELECT 'loyalty_stamps', (SELECT COUNT(*) FROM `janjiyan`.`loyalty_stamps`), (SELECT COUNT(*) FROM `loyalty_stamps`)
UNION ALL SELECT 'order_items', (SELECT COUNT(*) FROM `janjiyan`.`order_items`), (SELECT COUNT(*) FROM `order_items`)
UNION ALL SELECT 'order_status_logs', (SELECT COUNT(*) FROM `janjiyan`.`order_status_logs`), (SELECT COUNT(*) FROM `order_status_logs`)
UNION ALL SELECT 'payment_proofs', (SELECT COUNT(*) FROM `janjiyan`.`payment_proofs`), (SELECT COUNT(*) FROM `payment_proofs`)
UNION ALL SELECT 'reviews', (SELECT COUNT(*) FROM `janjiyan`.`reviews`), (SELECT COUNT(*) FROM `reviews`)
UNION ALL SELECT 'voucher_redemptions', (SELECT COUNT(*) FROM `janjiyan`.`voucher_redemptions`), (SELECT COUNT(*) FROM `voucher_redemptions`)
UNION ALL SELECT 'wa_messages', (SELECT COUNT(*) FROM `janjiyan`.`wa_messages`), (SELECT COUNT(*) FROM `wa_messages`)
UNION ALL SELECT 'wa_optins', (SELECT COUNT(*) FROM `janjiyan`.`wa_optins`), (SELECT COUNT(*) FROM `wa_optins`)
UNION ALL SELECT 'campaign_queue', (SELECT COUNT(*) FROM `janjiyan`.`campaign_queue`), (SELECT COUNT(*) FROM `campaign_queue`)
UNION ALL SELECT 'loyalty_stamp_rewards', (SELECT COUNT(*) FROM `janjiyan`.`loyalty_stamp_rewards`), (SELECT COUNT(*) FROM `loyalty_stamp_rewards`)
UNION ALL SELECT 'order_photos', (SELECT COUNT(*) FROM `janjiyan`.`order_photos`), (SELECT COUNT(*) FROM `order_photos`)
UNION ALL SELECT 'warranty_claims', (SELECT COUNT(*) FROM `janjiyan`.`warranty_claims`), (SELECT COUNT(*) FROM `warranty_claims`);

CREATE TEMPORARY TABLE migrasi_cek_user AS
SELECT 'audit_logs.actor_user_id' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`audit_logs` WHERE `actor_user_id` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `audit_logs` WHERE `actor_user_id` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'campaign_queue.sent_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`campaign_queue` WHERE `sent_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `campaign_queue` WHERE `sent_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'expenses.created_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`expenses` WHERE `created_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `expenses` WHERE `created_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'order_status_logs.user_id' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`order_status_logs` WHERE `user_id` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `order_status_logs` WHERE `user_id` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'orders.created_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`orders` WHERE `created_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `orders` WHERE `created_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'payment_proofs.verified_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`payment_proofs` WHERE `verified_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `payment_proofs` WHERE `verified_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'shop_members.user_id' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`shop_members` WHERE `user_id` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `shop_members` WHERE `user_id` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'staff_invitations.invited_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`staff_invitations` WHERE `invited_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `staff_invitations` WHERE `invited_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'standee_requests.created_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`standee_requests` WHERE `created_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `standee_requests` WHERE `created_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'subscription_payments.created_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`subscription_payments` WHERE `created_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `subscription_payments` WHERE `created_by` IS NOT NULL) AS tujuan_terisi
UNION ALL SELECT 'subscription_payments.verified_by' AS kolom, (SELECT COUNT(*) FROM `janjiyan`.`subscription_payments` WHERE `verified_by` IS NOT NULL) AS sumber_terisi, (SELECT COUNT(*) FROM `subscription_payments` WHERE `verified_by` IS NOT NULL) AS tujuan_terisi;

SELECT tabel, sumber, tujuan, IF(sumber = tujuan, 'ok', 'BEDA') AS hasil FROM migrasi_cek_baris;
SELECT kolom, sumber_terisi, tujuan_terisi, IF(sumber_terisi = tujuan_terisi, 'ok', 'BEDA') AS hasil FROM migrasi_cek_user;
SELECT (SELECT COALESCE(SUM(total), 0) FROM `janjiyan`.`orders`) AS total_order_sumber,
       (SELECT COALESCE(SUM(total), 0) FROM orders) AS total_order_tujuan;

DROP TABLE tmp_user_map;

-- Error di sini = ada cek yang beda; lihat tabel hasil di atas...
CREATE TEMPORARY TABLE migrasi_hasil (beda bigint, CONSTRAINT semua_cek_harus_sama CHECK (beda = 0));
INSERT INTO migrasi_hasil
SELECT (SELECT COUNT(*) FROM migrasi_cek_baris WHERE sumber <> tujuan)
     + (SELECT COUNT(*) FROM migrasi_cek_user WHERE sumber_terisi <> tujuan_terisi)
     + ((SELECT COALESCE(SUM(total), 0) FROM `janjiyan`.`orders`) <> (SELECT COALESCE(SUM(total), 0) FROM orders))
     + (SELECT COUNT(*) FROM order_items WHERE JSON_CONTAINS_PATH(services, 'one', '$[*].serviceId', '$[*].estDays'));
SELECT 'MIGRASI OK' AS hasil;
