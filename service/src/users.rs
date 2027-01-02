use std::ffi::CStr;

pub fn name(uid: u32) -> String {
    let mut buffer = vec![0; 1024];
    loop {
        let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result = std::ptr::null_mut();
        let code = unsafe {
            libc::getpwuid_r(
                uid,
                &mut entry,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut result,
            )
        };
        if code == libc::ERANGE {
            buffer.resize(buffer.len() * 2, 0);
        } else if code != 0 || result.is_null() {
            return uid.to_string();
        } else {
            return unsafe { CStr::from_ptr(entry.pw_name) }
                .to_string_lossy()
                .into_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_users_are_shown_as_their_number() {
        assert_eq!(name(0), "root");
        assert_eq!(name(3_999_999_999), "3999999999");
    }
}
