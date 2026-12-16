//! A local, user-scoped named pipe. Verify the server as well as its ACL.
use anyhow::{Result, ensure};
use std::{
    io,
    mem::{align_of, size_of},
    os::windows::io::AsRawHandle,
    ptr::{addr_of_mut, null_mut},
    time::Duration,
};
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_NO_DATA, ERROR_PIPE_BUSY, HANDLE, LocalFree},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Local(*mut std::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}
fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn sid(process: HANDLE) -> Result<String> {
    // The token, the aligned TOKEN_USER buffer and the converted string remain
    // alive until the SID has been copied into an owned string.
    unsafe {
        let mut token = null_mut();
        check(OpenProcessToken(process, TOKEN_QUERY, &mut token))?;
        let token = Handle(token);
        let mut bytes = 0;
        GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut bytes);
        ensure!(bytes as usize >= size_of::<TOKEN_USER>(), "identity");
        let mut buf = vec![0usize; (bytes as usize).div_ceil(align_of::<usize>())];
        check(GetTokenInformation(
            token.0,
            TokenUser,
            buf.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
        ))?;
        let user = &*buf.as_ptr().cast::<TOKEN_USER>();
        let mut out = null_mut();
        check(ConvertSidToStringSidW(user.User.Sid, &mut out))?;
        let _guard = Local(out.cast());
        let mut len = 0;
        while *out.add(len) != 0 {
            len += 1;
        }
        Ok(String::from_utf16(std::slice::from_raw_parts(out, len))?)
    }
}
#[derive(Clone)]
pub(super) struct Endpoint {
    sid: String,
    path: String,
}
impl Endpoint {
    pub fn current(suffix: &str) -> Result<Self> {
        let sid = sid(unsafe { GetCurrentProcess() })?;
        Ok(Self {
            path: format!(r"\\.\pipe\RuxHop-{sid}{suffix}"),
            sid,
        })
    }
    fn instance(&self, first: bool) -> Result<NamedPipeServer> {
        let dacl = format!("D:P(A;;GA;;;{})\0", self.sid)
            .encode_utf16()
            .collect::<Vec<_>>();
        // Windows copies the security descriptor as part of CreateNamedPipe.
        unsafe {
            let mut descriptor = null_mut();
            check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                dacl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            ))?;
            let _guard = Local(descriptor);
            let mut attrs = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            };
            Ok(ServerOptions::new()
                .reject_remote_clients(true)
                .first_pipe_instance(first)
                .create_with_security_attributes_raw(&self.path, addr_of_mut!(attrs).cast())?)
        }
    }
    pub async fn bind(self) -> Result<Listener> {
        Ok(Listener {
            pending: self.instance(true)?,
            endpoint: self,
        })
    }
    pub async fn connect(&self) -> Result<NamedPipeClient> {
        let mut attempts = 0;
        let pipe = loop {
            match ClientOptions::new().open(&self.path) {
                Ok(pipe) => break pipe,
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && attempts < 30 => {
                    attempts += 1;
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(e) => return Err(e.into()),
            }
        };
        unsafe {
            let mut pid = 0;
            check(GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid))?;
            let server = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            ensure!(!server.is_null(), "identity");
            ensure!(sid(Handle(server).0)? == self.sid, "identity");
        }
        Ok(pipe)
    }
}
pub(super) struct Listener {
    pending: NamedPipeServer,
    endpoint: Endpoint,
}
impl Listener {
    pub async fn accept(&mut self) -> Result<Option<NamedPipeServer>> {
        let connected = self.pending.connect().await;
        let current = std::mem::replace(&mut self.pending, self.endpoint.instance(false)?);
        match connected {
            Ok(()) => Ok(Some(current)),
            Err(e) if e.raw_os_error() == Some(ERROR_NO_DATA as i32) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
