-- Permissions & menu for Admin User Management
INSERT INTO permissions (id, code, description) VALUES
    ('22222222-2222-2222-2222-222222222209', 'users:read', 'View users list and details'),
    ('22222222-2222-2222-2222-222222222210', 'users:manage', 'Create, update, soft delete, or restore users')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.code IN ('users:read', 'users:manage')
WHERE r.slug = 'admin'
ON CONFLICT DO NOTHING;

INSERT INTO menus (id, parent_id, code, label, path, icon, sort_order, permission_code) VALUES
    ('33333333-3333-3333-3333-333333333304', NULL, 'users', 'Users', '/users', 'users', 10, 'users:read')
ON CONFLICT (code) DO NOTHING;
