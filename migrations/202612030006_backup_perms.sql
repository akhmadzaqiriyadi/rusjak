-- Permission for system backup & restore
INSERT INTO permissions (id, code, description) VALUES
    ('22222222-2222-2222-2222-222222222211', 'system:backup', 'Export and restore full system data backup')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.code = 'system:backup'
WHERE r.slug = 'admin'
ON CONFLICT DO NOTHING;
