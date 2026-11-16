use std::{io, path::Path};

use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
};

use crate::Shortcut;

struct Com {
    initialized: bool,
}

impl Com {
    fn enter() -> Self {
        // SAFETY: the call takes no pointer, and a success is balanced by `CoUninitialize` when this guard drops on the same thread.
        let result =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self {
            initialized: result.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: `CoInitializeEx` succeeded on this thread when the guard was made, and this is its one matching call.
            unsafe { CoUninitialize() };
        }
    }
}

fn quoted(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        return argument.to_owned();
    }
    format!("\"{}\"", argument.replace('"', "\\\""))
}

pub(crate) fn write(shortcut: &Shortcut, path: &Path) -> io::Result<()> {
    let _com = Com::enter();
    let arguments = shortcut
        .arguments
        .iter()
        .map(|argument| quoted(argument))
        .collect::<Vec<_>>()
        .join(" ");
    let icon = shortcut.icon.as_deref().unwrap_or(&shortcut.program);
    // SAFETY: `_com` keeps COM initialised on this thread for the whole block (when it is not, the first call fails), every string is an `HSTRING` that outlives its call, and the interfaces release themselves when they drop.
    unsafe {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io::Error::other)?;
        link.SetPath(&HSTRING::from(shortcut.program.as_path()))
            .map_err(io::Error::other)?;
        link.SetArguments(&HSTRING::from(arguments))
            .map_err(io::Error::other)?;
        if let Some(folder) = shortcut.program.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder))
                .map_err(io::Error::other)?;
        }
        link.SetDescription(&HSTRING::from(shortcut.description.as_str()))
            .map_err(io::Error::other)?;
        link.SetIconLocation(&HSTRING::from(icon), 0)
            .map_err(io::Error::other)?;
        let file: IPersistFile = link.cast().map_err(io::Error::other)?;
        file.Save(&HSTRING::from(path), true)
            .map_err(io::Error::other)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_argument_with_a_space_is_quoted() {
        assert_eq!(quoted("abc"), "abc");
        assert_eq!(quoted("two words"), "\"two words\"");
        assert_eq!(quoted(""), "\"\"");
    }
}
