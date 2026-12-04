-- Performance & Delta-Sync Indexes (Safe, Additive-Only, Zero Data Loss)
-- Compatible with MariaDB 10.6 (/update) and partisipasi-desktop SQLite transpiler (ALTER TABLE ... ADD KEY)

-- Composite indexes for POS, Portal, Reports, & Parent Auth
ALTER TABLE `payment_assignments` ADD KEY `idx_pa_student_year` (`student_id`, `academic_year_id`);
ALTER TABLE `payment_assignments` ADD KEY `idx_pa_year_status` (`academic_year_id`, `status`);
ALTER TABLE `payment_assignments` ADD KEY `idx_pa_student_type_year` (`student_id`, `payment_type_id`, `academic_year_id`);

ALTER TABLE `payments` ADD KEY `idx_payments_year_created` (`academic_year_id`, `created_at`);

ALTER TABLE `students` ADD KEY `idx_students_active_class` (`is_active`, `classroom_id`);
ALTER TABLE `students` ADD KEY `idx_students_parent_login` (`nisn`, `tanggal_lahir`, `is_active`);

ALTER TABLE `journals` ADD KEY `idx_journals_year_date_type` (`academic_year_id`, `date`, `type`);

ALTER TABLE `student_academic_histories` ADD KEY `idx_sah_year_class` (`academic_year_id`, `classroom_id`);
ALTER TABLE `student_academic_histories` ADD KEY `idx_sah_year_status` (`academic_year_id`, `status`);

-- Delta-sync indexes (?since= on updated_at / created_at)
ALTER TABLE `users` ADD KEY `idx_users_updated_at` (`updated_at`);
ALTER TABLE `users` ADD KEY `idx_users_created_at` (`created_at`);

ALTER TABLE `academic_years` ADD KEY `idx_ay_created_at` (`created_at`);
ALTER TABLE `classrooms` ADD KEY `idx_classrooms_created_at` (`created_at`);

ALTER TABLE `students` ADD KEY `idx_students_updated_at` (`updated_at`);
ALTER TABLE `students` ADD KEY `idx_students_created_at` (`created_at`);

ALTER TABLE `payment_types` ADD KEY `idx_pt_created_at` (`created_at`);
ALTER TABLE `payment_methods` ADD KEY `idx_pm_created_at` (`created_at`);

ALTER TABLE `payment_assignments` ADD KEY `idx_pa_updated_at` (`updated_at`);
ALTER TABLE `payment_assignments` ADD KEY `idx_pa_created_at` (`created_at`);

ALTER TABLE `payment_details` ADD KEY `idx_pd_created_at` (`created_at`);
ALTER TABLE `reliefs` ADD KEY `idx_reliefs_created_at` (`created_at`);
ALTER TABLE `journals` ADD KEY `idx_journals_created_at` (`created_at`);

ALTER TABLE `savings` ADD KEY `idx_savings_updated_at` (`updated_at`);
ALTER TABLE `savings` ADD KEY `idx_savings_created_at` (`created_at`);

ALTER TABLE `debts` ADD KEY `idx_debts_updated_at` (`updated_at`);
ALTER TABLE `debts` ADD KEY `idx_debts_created_at` (`created_at`);

ALTER TABLE `settings` ADD KEY `idx_settings_updated_at` (`updated_at`);

ALTER TABLE `student_academic_histories` ADD KEY `idx_sah_updated_at` (`updated_at`);
ALTER TABLE `student_academic_histories` ADD KEY `idx_sah_created_at` (`created_at`);

ALTER TABLE `online_payment_orders` ADD KEY `idx_op_updated_at` (`updated_at`);
ALTER TABLE `online_payment_items` ADD KEY `idx_opi_created_at` (`created_at`);
