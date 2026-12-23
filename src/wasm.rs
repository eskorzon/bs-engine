// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The engine as a WebAssembly module: one request at a time, as UTF-8 text.
//!
//! 1. `bs_prepare(length)` returns the address at which to write a request
//!    of that many bytes, or 0 if it is refused.
//! 2. `bs_run()` answers it and returns the reply's length in bytes.
//! 3. `bs_output()` returns the reply's address. Read it before the next
//!    call.
//!
//! The module owns both buffers, and the host never passes an address back.
//! Only the exported names need the exemption from the unsafe-code lint.
//! After a trap, discard the instance.

use crate::wire::refuse;
use crate::Error;
use std::cell::RefCell;

/// The longest request, and the longest reply, in bytes.
const REQUEST: usize = 2 * 1024 * 1024;
const REPLY: usize = 32 * 1024 * 1024;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn bs_prepare(length: usize) -> usize {
    OUTPUT.with(|slot| slot.take());
    INPUT.with(|slot| {
        let mut bytes = slot.take();
        if !(1..=REQUEST).contains(&length) {
            return 0;
        }
        bytes.clear();
        if bytes.try_reserve_exact(length).is_err() {
            return 0;
        }
        bytes.resize(length, 0);
        let address = bytes.as_mut_ptr() as usize;
        slot.replace(bytes);
        address
    })
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn bs_run() -> usize {
    let bytes = INPUT.with(|slot| slot.take());
    let mut reply = match std::str::from_utf8(&bytes) {
        Ok(text) if !text.is_empty() => crate::run(text),
        _ => refuse(Error::Invalid("a request is UTF-8 text")),
    };
    if reply.len() > REPLY {
        reply = refuse(Error::Invalid("the reply is too long"));
    }
    let length = reply.len();
    OUTPUT.with(|slot| slot.replace(reply));
    length
}

#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn bs_output() -> usize {
    OUTPUT.with(|slot| slot.borrow().as_ptr() as usize)
}
