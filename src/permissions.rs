use pumpkin_plugin_api_v0_2::{
    Context, Result,
    permission::{Permission, PermissionChild, PermissionDefault, PermissionLevel},
};

pub const PERM_ABOUT: &str = "Trollify:about";
pub const PERM_USE: &str = "Trollify:use";
pub const PERM_ADMIN: &str = "Trollify:admin";
pub const PERM_EXEMPT: &str = "Trollify:exempt";

pub fn register(context: &Context) -> Result<()> {
    let about = Permission {
        node: PERM_ABOUT.into(),
        description: "View Trollify info, help, stats, and personal language".into(),
        default: PermissionDefault::Allow,
        children: vec![],
    };

    let use_troll = Permission {
        node: PERM_USE.into(),
        description: "Access /troll command and GUI".into(),
        default: PermissionDefault::Op(PermissionLevel::Two),
        children: vec![],
    };

    let exempt = Permission {
        node: PERM_EXEMPT.into(),
        description: "Protects player from being trolled by non-admins".into(),
        default: PermissionDefault::Op(PermissionLevel::Four),
        children: vec![],
    };

    let admin = Permission {
        node: PERM_ADMIN.into(),
        description: "Administrative Trollify commands".into(),
        default: PermissionDefault::Op(PermissionLevel::Three),
        children: vec![
            PermissionChild {
                node: PERM_USE.into(),
                value: true,
            },
            PermissionChild {
                node: PERM_ABOUT.into(),
                value: true,
            },
        ],
    };

    context.register_permission(&about)?;
    context.register_permission(&use_troll)?;
    context.register_permission(&exempt)?;
    context.register_permission(&admin)?;
    Ok(())
}