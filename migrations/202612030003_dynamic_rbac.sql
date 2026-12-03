-- Dynamic RBAC: roles, permissions, menus, role_permissions, user_roles
CREATE TABLE IF NOT EXISTS roles (
    id UUID PRIMARY KEY,
    slug VARCHAR(50) NOT NULL UNIQUE,
    name VARCHAR(100) NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS permissions (
    id UUID PRIMARY KEY,
    code VARCHAR(100) NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS menus (
    id UUID PRIMARY KEY,
    parent_id UUID REFERENCES menus(id) ON DELETE SET NULL,
    code VARCHAR(100) NOT NULL UNIQUE,
    label VARCHAR(100) NOT NULL,
    path VARCHAR(255) NOT NULL,
    icon VARCHAR(50) NOT NULL DEFAULT 'circle',
    sort_order INT NOT NULL DEFAULT 0,
    permission_code VARCHAR(100) REFERENCES permissions(code) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE IF NOT EXISTS user_roles (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

-- Seed default roles
INSERT INTO roles (id, slug, name, description) VALUES
    ('11111111-1111-1111-1111-111111111101', 'admin', 'Administrator', 'Full system access'),
    ('11111111-1111-1111-1111-111111111102', 'user', 'Standard User', 'Default user role')
ON CONFLICT (slug) DO NOTHING;

-- Seed default permissions
INSERT INTO permissions (id, code, description) VALUES
    ('22222222-2222-2222-2222-222222222201', 'pockets:read', 'View pockets'),
    ('22222222-2222-2222-2222-222222222202', 'pockets:create', 'Create new pocket'),
    ('22222222-2222-2222-2222-222222222203', 'pockets:debit', 'Debit pocket balance'),
    ('22222222-2222-2222-2222-222222222204', 'menus:read', 'View accessible menus'),
    ('22222222-2222-2222-2222-222222222205', 'rbac:manage', 'Manage roles, permissions, and menus')
ON CONFLICT (code) DO NOTHING;

-- Seed default menus
INSERT INTO menus (id, parent_id, code, label, path, icon, sort_order, permission_code) VALUES
    ('33333333-3333-3333-3333-333333333301', NULL, 'dashboard', 'Dashboard', '/dashboard', 'layout-dashboard', 1, NULL),
    ('33333333-3333-3333-3333-333333333302', NULL, 'pockets', 'Pockets', '/pockets', 'wallet', 2, 'pockets:read'),
    ('33333333-3333-3333-3333-333333333303', NULL, 'rbac_settings', 'Access Control', '/settings/rbac', 'shield', 99, 'rbac:manage')
ON CONFLICT (code) DO NOTHING;

-- Assign all permissions to admin
INSERT INTO role_permissions (role_id, permission_id)
SELECT '11111111-1111-1111-1111-111111111101', id FROM permissions
ON CONFLICT DO NOTHING;

-- Assign standard permissions to user
INSERT INTO role_permissions (role_id, permission_id)
SELECT '11111111-1111-1111-1111-111111111102', id
FROM permissions
WHERE code IN ('pockets:read', 'pockets:create', 'pockets:debit', 'menus:read')
ON CONFLICT DO NOTHING;

-- Backfill existing users into user_roles based on users.role
INSERT INTO user_roles (user_id, role_id)
SELECT u.id, r.id
FROM users u
JOIN roles r ON r.slug = u.role
ON CONFLICT DO NOTHING;
