pub struct Cmdbuf<const LEN: usize> {
    buf: [u8; LEN],
    pos: usize
}

impl<const LEN: usize> Cmdbuf<LEN> {
    pub fn new() -> Self {
        Cmdbuf {
            buf: [0;LEN],
            pos: 0,
        }
    }
    pub fn append(&mut self, b: u8) -> Result<(), ()> {
        if self.pos >= LEN { return Err(()) }
        self.buf[self.pos] = b;
        self.pos += 1;
        return Ok(());
    }

    pub fn append_slice(&mut self, bytes: &[u8], n: Option<usize>) -> Result<(), ()> {
        let mut data_len: usize = bytes.len();
        match n {
            Some(v) if v <= data_len => { data_len = v }
            _ => {}
        }
        for b in bytes.iter().take(data_len) {
            self.append(*b)?;
        }
        return Ok(());
    }

    pub fn reset(&mut self) {
        self.pos = 0;
    }

    pub fn get(&self) -> &[u8] {
        &self.buf[0..self.pos]
    }

    pub fn get_slice(&self, start: isize, stop: isize) -> Result<&[u8], ()> {
        let mut _start: usize;
        let mut _stop: usize;
        match start {
            ..0 if self.pos as isize + start >= 0 => { _start = (self.pos as isize + start) as usize }
            0.. if start < self.pos as isize => { _start = start as usize }
            _ => { return  Err(()) }
        }
        match stop {
            ..0 if self.pos as isize + stop >= 0 => { _stop = (self.pos as isize + stop) as usize }
            0.. if stop < self.pos as isize => { _stop = stop as usize }
            _ => { return  Err(()) }
        }
        if (_start >= self.pos) || (_stop >= self.pos) || (_start > _stop) { return Err(()) }
        return Ok(&self.buf[_start..=_stop]);
    }

    pub fn iter_tokens<D: Fn(u8) -> bool>(&self, delim_cond: D) -> CmdbufTokens<'_, D> {
        CmdbufTokens::new(&self.buf[0..self.pos], self.pos, delim_cond)
    }
}

pub struct CmdbufTokens<'a, D: Fn(u8) -> bool> {
    buf: &'a [u8],
    len: usize,
    delim_cond: D,
    tok_start: usize,
}

impl<'a, D: Fn(u8) -> bool> CmdbufTokens<'a, D> {
    pub fn new(buf: &'a[u8], len: usize, delim_cond: D) -> Self{
        Self {
            buf: buf,
            delim_cond: delim_cond,
            len: len,
            tok_start: 0,
        }
    }
}

impl<'a, D: Fn(u8) -> bool> Iterator for CmdbufTokens<'a, D> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.tok_start >= self.len { return None }

        while (self.delim_cond)(self.buf[self.tok_start]) {
            self.tok_start = self.tok_start + 1;
            if self.tok_start >= self.len { return None }
        }

        let curr_start = self.tok_start;
        let mut curr_end = self.len;

        for (i, sym) in self.buf[self.tok_start..].iter().enumerate() {
            if (self.delim_cond)(*sym) {
                curr_end = i + self.tok_start;
                break;
            }
        }
        self.tok_start = curr_end;
        return Some(&self.buf[curr_start..curr_end])
    }
}