-- Perbaiki status tagihan yang memiliki keringanan sebagian dan sudah dibayar habis menjadi 'lunas'
UPDATE payment_assignments
SET status = 'lunas',
    updated_at = CURRENT_TIMESTAMP
WHERE (amount - paid_amount - relief_amount) <= 0
  AND paid_amount > 0
  AND status != 'lunas';
