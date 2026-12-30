//! A component that fails while it starts, made from one that loads. A plugin written with the SDK
//! cannot have a constructor: that takes unsafe code, which the workspace forbids.

/// `component` with one more core module at its end, whose start function traps: the component
/// compiles and links as before, and traps when it is instantiated.
pub fn trapping_at_start(component: &[u8]) -> Vec<u8> {
    /// `(module (func unreachable) (start 0))`
    const MODULE: &[u8] = &[
        0, b'a', b's', b'm', 1, 0, 0, 0, // a core module
        1, 4, 1, 0x60, 0, 0, // the type () -> ()
        3, 2, 1, 0, // one function of it
        8, 1, 0, // which is the start function
        10, 5, 1, 3, 0, 0x00, 0x0b, // unreachable, end
    ];
    let index = u8::try_from(core_modules(component)).expect("an index");
    let size = u8::try_from(MODULE.len()).expect("a size");
    assert!(index < 128 && size < 128, "numbers of one byte");
    let mut trapping = component.to_vec();
    trapping.extend([1, size]);
    trapping.extend(MODULE);
    // One core instance of that module, without arguments.
    trapping.extend([2, 4, 1, 0, index, 0]);
    trapping
}

/// How many core modules `component` holds at its top level: its sections of the id 1.
fn core_modules(component: &[u8]) -> usize {
    // Past the magic number and the version.
    let mut at = 8;
    let mut modules = 0;
    while at < component.len() {
        if component[at] == 1 {
            modules += 1;
        }
        at += 1;
        // The section's size, seven bits a byte, the lowest first.
        let (mut size, mut shift) = (0, 0);
        loop {
            let byte = component[at];
            at += 1;
            size |= usize::from(byte & 0x7f) << shift;
            shift += 7;
            if byte < 0x80 {
                break;
            }
        }
        at += size;
    }
    modules
}
