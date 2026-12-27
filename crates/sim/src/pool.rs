use serde::{Deserialize, Serialize};

/// Generational handle: low 16 bits index, high 16 bits generation.
#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Id(pub u32);

impl Id {
    pub const NONE: Id = Id(u32::MAX);
    pub fn idx(self) -> usize {
        (self.0 & 0xffff) as usize
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Slot<T> {
    generation: u16,
    val: Option<T>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pool<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u16>,
    live: u32,
}

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Pool { slots: Vec::new(), free: Vec::new(), live: 0 }
    }
}

impl<T> Pool<T> {
    pub fn insert_with(&mut self, f: impl FnOnce(Id) -> T) -> Id {
        self.live += 1;
        let i = match self.free.pop() {
            Some(i) => i as usize,
            None => {
                assert!(self.slots.len() < 0xfffe, "entity pool exhausted");
                self.slots.push(Slot { generation: 0, val: None });
                self.slots.len() - 1
            }
        };
        let id = Id(i as u32 | (self.slots[i].generation as u32) << 16);
        self.slots[i].val = Some(f(id));
        id
    }
    pub fn remove(&mut self, id: Id) -> Option<T> {
        let s = self.slots.get_mut(id.idx())?;
        if s.generation as u32 != id.0 >> 16 {
            return None;
        }
        let v = s.val.take()?;
        s.generation = s.generation.wrapping_add(1) & 0x7fff;
        self.free.push(id.idx() as u16);
        self.live -= 1;
        Some(v)
    }
    pub fn get(&self, id: Id) -> Option<&T> {
        self.slots.get(id.idx()).filter(|s| s.generation as u32 == id.0 >> 16)?.val.as_ref()
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut T> {
        self.slots.get_mut(id.idx()).filter(|s| s.generation as u32 == id.0 >> 16)?.val.as_mut()
    }
    /// Take a value out temporarily; it must go back with `put`.
    pub fn take(&mut self, i: usize) -> Option<T> {
        self.slots[i].val.take()
    }
    pub fn put(&mut self, i: usize, v: T) {
        self.slots[i].val = Some(v);
    }
    /// The handle still belongs to something, even if it was taken out for now.
    pub fn held(&self, id: Id) -> bool {
        self.slots.get(id.idx()).is_some_and(|s| s.generation as u32 == id.0 >> 16)
    }
    /// Give up the place of a value that was taken and will not come back.
    pub fn forget(&mut self, id: Id) {
        if self.held(id) {
            let s = &mut self.slots[id.idx()];
            s.val = None;
            s.generation = s.generation.wrapping_add(1) & 0x7fff;
            self.free.push(id.idx() as u16);
            self.live -= 1;
        }
    }
    /// Everyone has the handle of their own place, and only empty places are free.
    pub fn whole(&self, id: impl Fn(&T) -> Id) -> bool {
        let mut free = vec![false; self.slots.len()];
        let once = self.free.iter().all(|i| free.get_mut(*i as usize).is_some_and(|f| !std::mem::replace(f, true)));
        let own = |(i, s): (usize, &Slot<T>)| match &s.val {
            Some(v) => !free[i] && id(v).0 == i as u32 | (s.generation as u32) << 16,
            None => true,
        };
        once && self.slots.len() < 0xffff && self.live as usize + self.free.len() == self.slots.len() && self.slots.iter().enumerate().all(own)
    }
    pub fn at(&self, i: usize) -> Option<&T> {
        self.slots.get(i)?.val.as_ref()
    }
    pub fn at_mut(&mut self, i: usize) -> Option<&mut T> {
        self.slots.get_mut(i)?.val.as_mut()
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.slots.iter().filter_map(|s| s.val.as_ref())
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.slots.iter_mut().filter_map(|s| s.val.as_mut())
    }
    /// Slot count, for index loops.
    pub fn cap(&self) -> usize {
        self.slots.len()
    }
    pub fn len(&self) -> usize {
        self.live as usize
    }
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }
}
