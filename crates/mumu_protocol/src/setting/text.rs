use vstd::prelude::*;

use super::Size;

verus! {

pub open spec fn is_digit(c: char) -> bool {
    '0' <= c <= '9'
}

pub open spec fn digit_value(c: char) -> nat {
    (c as u32 - '0' as u32) as nat
}

pub open spec fn value(digits: Seq<char>) -> nat
    decreases digits.len(),
{
    if digits.len() == 0 {
        0
    } else {
        value(digits.drop_last()) * 10 + digit_value(digits.last())
    }
}

pub open spec fn canonical(digits: Seq<char>) -> bool {
    &&& digits.len() > 0
    &&& forall|i: int| 0 <= i < digits.len() ==> is_digit(#[trigger] digits[i])
    &&& digits.len() == 1 || digits[0] != '0'
}

pub open spec fn fraction() -> Seq<char> {
    ".000000"@
}

pub open spec fn integer_part(text: Seq<char>) -> Seq<char> {
    let end = text.len() - fraction().len();
    if end >= 0 && text.subrange(end, text.len() as int) == fraction() {
        text.subrange(0, end)
    } else {
        text
    }
}

pub open spec fn is_whole(text: Seq<char>, n: nat) -> bool {
    canonical(integer_part(text)) && value(integer_part(text)) == n
}

pub open spec fn decimal(n: nat) -> Seq<char>
    decreases n,
{
    if n < 10 {
        seq![('0' as u32 + n) as char]
    } else {
        decimal(n / 10).push(('0' as u32 + n % 10) as char)
    }
}

pub proof fn decimal_is_canonical(n: nat)
    ensures
        canonical(decimal(n)),
        value(decimal(n)) == n,
        n > 0 ==> decimal(n)[0] != '0',
    decreases n,
{
    let text = decimal(n);
    if n < 10 {
        assert(text.drop_last() =~= Seq::<char>::empty());
        assert(value(Seq::<char>::empty()) == 0);
    } else {
        let prefix = decimal(n / 10);
        decimal_is_canonical(n / 10);
        assert(text.drop_last() =~= prefix);
        assert(n / 10 * 10 + n % 10 == n) by (nonlinear_arith);
        assert(forall|i: int| 0 <= i < prefix.len() ==> text[i] == prefix[i]);
    }
}

pub proof fn written_whole_reads_back(n: nat)
    ensures
        is_whole(decimal(n), n),
{
    reveal_strlit(".000000");
    decimal_is_canonical(n);
    let text = decimal(n);
    if text.len() >= 7 {
        assert(text.subrange(text.len() - 7, text.len() as int)[0] != fraction()[0]);
    }
}

proof fn prefix_value_is_smaller(digits: Seq<char>, k: int)
    requires
        canonical(digits),
        0 <= k <= digits.len(),
    ensures
        value(digits.subrange(0, k)) <= value(digits),
    decreases digits.len(),
{
    if k < digits.len() {
        let rest = digits.drop_last();
        if rest.len() > 0 {
            assert(forall|i: int| 0 <= i < rest.len() ==> rest[i] == digits[i]);
            prefix_value_is_smaller(rest, k);
            assert(rest.subrange(0, k) =~= digits.subrange(0, k));
        } else {
            assert(digits.subrange(0, k) =~= Seq::<char>::empty());
            assert(value(Seq::<char>::empty()) == 0);
        }
        let shorter = value(rest);
        assert(shorter * 10 + digit_value(digits.last()) >= shorter) by (nonlinear_arith);
    } else {
        assert(digits.subrange(0, k) =~= digits);
    }
}

fn has_fraction(text: &str, len: usize) -> (found: bool)
    requires
        len == text@.len(),
    ensures
        found <==> len >= 7 && text@.subrange(len - 7, len as int) == fraction(),
{
    proof {
        reveal_strlit(".000000");
    }
    if len < 7 {
        return false;
    }
    let start = len - 7;
    let mut i = 0;
    while i < 7
        invariant
            len == text@.len(),
            start == len - 7,
            i <= 7,
            fraction() == seq!['.', '0', '0', '0', '0', '0', '0'],
            forall|j: int| 0 <= j < i ==> text@[start + j] == fraction()[j],
        decreases 7 - i,
    {
        let expected = if i == 0 {
            '.'
        } else {
            '0'
        };
        if text.get_char(start + i) != expected {
            assert(text@.subrange(start as int, len as int)[i as int] != fraction()[i as int]);
            return false;
        }
        i += 1;
    }
    assert(text@.subrange(start as int, len as int) =~= fraction());
    true
}

pub fn read_whole(text: &str) -> (n: Option<u32>)
    ensures
        match n {
            Some(n) => is_whole(text@, n as nat),
            None => forall|n: nat| n <= u32::MAX ==> !is_whole(text@, n),
        },
{
    let len = text.unicode_len();
    let end = if has_fraction(text, len) {
        len - 7
    } else {
        len
    };
    let ghost digits = integer_part(text@);
    proof {
        reveal_strlit(".000000");
    }
    assert(digits =~= text@.subrange(0, end as int));
    if end == 0 {
        return None;
    }
    if end > 1 && text.get_char(0) == '0' {
        assert(digits[0] == '0');
        return None;
    }
    assert(digits.subrange(0, 0) =~= Seq::<char>::empty());
    assert(value(Seq::<char>::empty()) == 0);
    let mut total: u32 = 0;
    let mut i = 0;
    while i < end
        invariant
            digits == integer_part(text@),
            digits =~= text@.subrange(0, end as int),
            0 < end <= text@.len(),
            end == 1 || digits[0] != '0',
            i <= end,
            forall|j: int| 0 <= j < i ==> is_digit(#[trigger] digits[j]),
            total as nat == value(digits.subrange(0, i as int)),
        decreases end - i,
    {
        let c = text.get_char(i);
        assert(digits[i as int] == c);
        if c < '0' || c > '9' {
            assert(!is_digit(digits[i as int]));
            return None;
        }
        let digit = (c as u32) - ('0' as u32);
        proof {
            assert(digits.subrange(0, i + 1).drop_last() =~= digits.subrange(0, i as int));
            assert(digits.subrange(0, i + 1).last() == c);
        }
        if total > (u32::MAX - digit) / 10 {
            proof {
                assert(total as nat * 10 + digit as nat > u32::MAX) by (nonlinear_arith)
                    requires
                        total > (u32::MAX - digit) / 10,
                        digit <= 9,
                ;
                if canonical(digits) {
                    prefix_value_is_smaller(digits, i + 1);
                }
            }
            return None;
        }
        total = total * 10 + digit;
        i += 1;
    }
    assert(digits.subrange(0, end as int) =~= digits);
    Some(total)
}

pub open spec fn flag_text(enabled: bool) -> Seq<char> {
    if enabled {
        "true"@
    } else {
        "false"@
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Structural)]
pub enum Mode {
    Tablet(Size),
    Phone(Size),
    Widescreen(Size),
    Custom,
}

pub open spec fn mode_text(mode: Mode) -> Seq<char> {
    match mode {
        Mode::Tablet(Size::VeryLarge) => "tablet.0"@,
        Mode::Tablet(Size::Large) => "tablet.1"@,
        Mode::Tablet(Size::Medium) => "tablet.2"@,
        Mode::Tablet(Size::Small) => "tablet.3"@,
        Mode::Phone(Size::VeryLarge) => "phone.0"@,
        Mode::Phone(Size::Large) => "phone.1"@,
        Mode::Phone(Size::Medium) => "phone.2"@,
        Mode::Phone(Size::Small) => "phone.3"@,
        Mode::Widescreen(Size::VeryLarge) => "widescreen.0"@,
        Mode::Widescreen(Size::Large) => "widescreen.1"@,
        Mode::Widescreen(Size::Medium) => "widescreen.2"@,
        Mode::Widescreen(Size::Small) => "widescreen.3"@,
        Mode::Custom => "custom"@,
    }
}

impl Mode {
    pub fn read(text: &str) -> (mode: Option<Mode>)
        ensures
            match mode {
                Some(mode) => text@ == mode_text(mode),
                None => forall|mode: Mode| text@ != mode_text(mode),
            },
    {
        let sizes = [Size::VeryLarge, Size::Large, Size::Medium, Size::Small];
        let mut i = 0;
        while i < 4
            invariant
                sizes@ == seq![Size::VeryLarge, Size::Large, Size::Medium, Size::Small],
                i <= 4,
                forall|j: int|
                    0 <= j < i ==> {
                        &&& text@ != mode_text(Mode::Tablet(#[trigger] sizes@[j]))
                        &&& text@ != mode_text(Mode::Phone(sizes@[j]))
                        &&& text@ != mode_text(Mode::Widescreen(sizes@[j]))
                    },
            decreases 4 - i,
        {
            let size = sizes[i];
            if text == Mode::Tablet(size).text() {
                return Some(Mode::Tablet(size));
            }
            if text == Mode::Phone(size).text() {
                return Some(Mode::Phone(size));
            }
            if text == Mode::Widescreen(size).text() {
                return Some(Mode::Widescreen(size));
            }
            i += 1;
        }
        if text == Mode::Custom.text() {
            return Some(Mode::Custom);
        }
        proof {
            assert forall|mode: Mode| text@ != mode_text(mode) by {
                match mode {
                    Mode::Tablet(size) | Mode::Phone(size) | Mode::Widescreen(size) => {
                        let j: int = match size {
                            Size::VeryLarge => 0,
                            Size::Large => 1,
                            Size::Medium => 2,
                            Size::Small => 3,
                        };
                        assert(sizes@[j] == size);
                    },
                    Mode::Custom => {},
                }
            }
        }
        None
    }
}

pub proof fn mode_text_is_unique(a: Mode, b: Mode)
    ensures
        mode_text(a) == mode_text(b) ==> a == b,
{
}

}

#[verus_verify]
#[verus_spec(ensures final(out)@ == old(out)@ + decimal(n as nat), decreases n)]
fn write_digits(n: u32, out: &mut String) {
    if n >= 10 {
        write_digits(n / 10, out);
    }
    out.push((b'0' + (n % 10) as u8) as char);
}

#[verus_verify]
#[verus_spec(text => ensures text@ == decimal(n as nat))]
pub fn whole(n: u32) -> String {
    let mut text = String::new();
    write_digits(n, &mut text);
    proof! {
        assert(text@ =~= decimal(n as nat));
    }
    text
}

#[verus_verify]
#[verus_spec(text => ensures text@ == flag_text(enabled))]
pub fn flag(enabled: bool) -> &'static str {
    if enabled {
        "true"
    } else {
        "false"
    }
}

#[verus_verify]
#[verus_spec(enabled => ensures match enabled {
    Some(enabled) => text@ == flag_text(enabled),
    None => forall|enabled: bool| text@ != flag_text(enabled),
})]
pub fn read_flag(text: &str) -> Option<bool> {
    if text == flag(true) {
        Some(true)
    } else if text == flag(false) {
        Some(false)
    } else {
        None
    }
}

#[verus_verify]
impl Mode {
    #[verus_spec(text => ensures text@ == mode_text(self))]
    pub fn text(self) -> &'static str {
        match self {
            Mode::Tablet(Size::VeryLarge) => "tablet.0",
            Mode::Tablet(Size::Large) => "tablet.1",
            Mode::Tablet(Size::Medium) => "tablet.2",
            Mode::Tablet(Size::Small) => "tablet.3",
            Mode::Phone(Size::VeryLarge) => "phone.0",
            Mode::Phone(Size::Large) => "phone.1",
            Mode::Phone(Size::Medium) => "phone.2",
            Mode::Phone(Size::Small) => "phone.3",
            Mode::Widescreen(Size::VeryLarge) => "widescreen.0",
            Mode::Widescreen(Size::Large) => "widescreen.1",
            Mode::Widescreen(Size::Medium) => "widescreen.2",
            Mode::Widescreen(Size::Small) => "widescreen.3",
            Mode::Custom => "custom",
        }
    }
}
