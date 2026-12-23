-- Covering & Composite Indexes for MariaDB 10.6+ (Additive-Only, Zero Data Loss)
-- Compatible with MariaDB 10.6 (/update) and partisipasi-desktop SQLite transpiler (ALTER TABLE ... ADD KEY)

-- Covering index for payment_details split aggregation (Bulanan/SPP vs Bebas)
ALTER TABLE `payment_details` ADD KEY `idx_pd_payment_assign_amount` (`payment_id`, `payment_assignment_id`, `amount`);

-- Covering index for date-range revenue totals (per-month, daily finance, dashboard)
ALTER TABLE `payments` ADD KEY `idx_payments_created_at_amount` (`created_at`, `total_amount`);

-- Composite index for per-student payment history ordered by date
ALTER TABLE `payments` ADD KEY `idx_payments_student_created` (`student_id`, `created_at`);

-- Composite index for per-user Bearer token lookup on desktop sync API
ALTER TABLE `user_tokens` ADD KEY `idx_ut_token_user_expires` (`token`, `user_id`, `expires_at`);
