pub type IndexType = u32;

pub struct DancingVecIter<'a> {
  vec: &'a DancingVec,
  next: IndexType,
}

impl<'a> Iterator for DancingVecIter<'a> {
  type Item = usize;

  fn next(&mut self) -> Option<Self::Item> {
    if self.next < self.vec.unhidden {
      let loc = self.vec.domain[self.next as usize];
      self.next += 1;
      Some(loc as usize)
    } else {
      None
    }
  }
}

#[derive(Debug)]
pub struct DancingVec {
  domain: Vec<IndexType>,
  inverse: Vec<IndexType>,
  unhidden: IndexType,
}

impl DancingVec {

  pub fn with_capacity(capacity: IndexType) -> DancingVec {
    DancingVec{domain: Vec::with_capacity(capacity as usize),
      inverse: Vec::with_capacity(capacity as usize),
      unhidden: 0}
  }

  pub fn set(&mut self, size: IndexType) {
    self.unhidden = size;
    self.domain = (0..size).collect();
    self.inverse = (0..size).collect();
  }

  pub fn init(size: IndexType) -> DancingVec {
    let identity = (0..size).collect::<Vec<_>>();
    DancingVec{domain: identity.clone(), inverse: identity, unhidden: size}
  }

  /// Is the given id visible?
  pub fn is_visible(&self, id: IndexType) -> bool {
    self.inverse[id as usize] < self.unhidden
  }

  pub fn get(&self, id: IndexType) -> Option<usize> {
    let pos = self.inverse[id as usize];
    if pos < self.unhidden {
      Some(id as usize)
    } else { None }
  }

  /// Iterate through the unhidden items.
  pub fn iter(&self) -> DancingVecIter<'_> {
    DancingVecIter{vec: self, next: 0}
  }

  /// Are all the items hidden?
  pub fn is_empty(&self) -> bool {
    self.unhidden == 0
  }

  /// Get the number of unhidden items.
  pub fn len(&self) -> usize {
    self.unhidden as usize
  }

  fn swap(&mut self, left: IndexType, right: IndexType) {
    self.domain.swap(left as usize, right as usize);
    self.inverse.swap(self.domain[right as usize] as usize, self.domain[left as usize] as usize);
  }

  /// Hide a given id from the current list.
  pub fn hide(&mut self, id: IndexType) -> bool {
    let loc = self.inverse[id as usize];
    if loc < self.unhidden {
      self.unhidden -= 1;
      self.swap(loc, self.unhidden);
      true
    } else {
      false
    }
  }

  /// Unhide the most recently hidden item.
  pub fn unhide(&mut self) {
    if (self.unhidden as usize) < self.domain.len() {
      self.unhidden += 1;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::DancingVec;

  fn validate(vec: &DancingVec) {
    let mut done = vec![false; vec.domain.len()];
    for i in 0..vec.domain.len() {
      done[vec.domain[i] as usize] = true;
      assert_eq!(i, vec.inverse[vec.domain[i] as usize] as usize);
    }
    assert!(done.iter().all(|x| *x), "didn't have all numbers!");
  }

  #[test]
  fn test_adding() {
    let mut dancing = DancingVec::with_capacity(20);
    assert_eq!(true, dancing.is_empty());
    validate(&dancing);
    dancing.set(15);
    assert_eq!(false, dancing.is_empty());
    assert_eq!(15, dancing.len());
    assert_eq!((0..15).collect::<Vec<_>>(), dancing.iter().collect::<Vec<_>>());

    // delete the even id's
    for id in (0..=15).step_by(2) {
      dancing.hide(id);
    }
    validate(&dancing);
    assert_eq!(7, dancing.len());
    let mut sorted = dancing.iter().collect::<Vec<_>>();
    sorted.sort();
    assert_eq!(vec![1, 3, 5, 7, 9, 11, 13], sorted);

    for _ in 0..4 {
      dancing.unhide();
    }
    validate(&dancing);
    assert_eq!(11, dancing.len());
    let mut sorted = dancing.iter().collect::<Vec<_>>();
    sorted.sort();
    assert_eq!(vec![1, 3, 5, 7, 8, 9, 10, 11, 12, 13, 14], sorted);
  }

  #[test]
  fn test_ordering() {
    let mut data = DancingVec::init(10);
    validate(&data);
    assert_eq!(10, data.len());
    assert_eq!((0..10).collect::<Vec<_>>(), data.iter().collect::<Vec<_>>());
    // won't do anything
    data.unhide();
    validate(&data);
    for i in [2, 5, 3, 7] {
      assert_eq!(true, data.hide(i));
    }
    assert_eq!(false, data.hide(2));
    validate(&data);
    assert_eq!(6, data.len());
    assert_eq!(vec![0, 1, 9, 6, 4, 8], data.iter().collect::<Vec<_>>());

    data.unhide();
    assert_eq!(vec![0, 1, 9, 6, 4, 8, 7], data.iter().collect::<Vec<_>>());
    data.unhide();
    validate(&data);
    assert_eq!(8, data.len());
    assert_eq!(vec![0, 1, 9, 6, 4, 8, 7, 3],
               data.iter().collect::<Vec<_>>());

    // Test the cases for get.
    assert_eq!(Some(9), data.get(9));
    assert_eq!(None, data.get(2));

    assert_eq!(vec![0, 1, 9, 6, 4, 8, 7, 3, 5, 2],
               data.domain);
    assert_eq!(vec![0, 1, 9, 7, 4, 8, 3, 6, 5, 2],
               data.inverse);
  }
}