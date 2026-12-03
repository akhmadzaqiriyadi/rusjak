-- Soft delete support + permissions for delete/import/export
ALTER TABLE users
ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMPTZ;

ALTER TABLE pockets
ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS idx_pockets_user_active
ON pockets (user_id)
WHERE deleted_at IS NULL;

INSERT INTO permissions (id, code, description) VALUES
    ('22222222-2222-2222-2222-222222222206', 'pockets:delete', 'Soft delete or restore pockets'),
    ('22222222-2222-2222-2222-222222222207', 'pockets:import', 'Bulk import pockets from XLSX'),
    ('22222222-2222-2222-2222-222222222208', 'pockets:export', 'Export pockets to CSV/XLSX')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.code IN ('pockets:delete', 'pockets:import', 'pockets:export')
WHERE r.slug IN ('admin', 'user')
ON CONFLICT DO NOTHING;
