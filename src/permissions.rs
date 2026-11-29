use pumpkin_plugin_api_v0_2::{
    Context, Result,
    permission::{Permission, PermissionChild, PermissionDefault, PermissionLevel},
};

pub const PERM_ABOUT: &str = "Trollify:about";
pub const PERM_USE: &str = "Trollify:use";
pub const PERM_ADMIN: &str = "Trollify:admin";

pub fn register(context: &Context) -> Result<()> {
    let about = Permission {
        node: PERM_ABOUT.into(),
        description: "Просмотр информации и справки плагина Trollify".into(),
        default: PermissionDefault::Allow,
        children: vec![],
    };

    let use_troll = Permission {
        node: PERM_USE.into(),
        description: "Доступ к главной команде /troll".into(),
        default: PermissionDefault::Op(PermissionLevel::Two),
        children: vec![],
    };

    let admin = Permission {
        node: PERM_ADMIN.into(),
        description: "Административные команды Trollify (checkupdate и др.)".into(),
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
    context.register_permission(&admin)?;
    Ok(())
}