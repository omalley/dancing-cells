use std::fmt::Debug;
use std::ops::{Bound, Range, RangeBounds};
use crate::vec::{IndexType, DancingVec};

#[derive(Debug)]
struct ItemHeader<ItemName:Debug, Color:Debug+Eq> {
  name: ItemName,
  // the number of times it must be satisfied
  target: Range<IndexType>,
  /// Which choices satisfy this item?
  choices: Vec<ItemAlternative<Color>>,
}

/// An item from a choice, so a non-empty value in the sparse grid.
/// Some(color) is only compatible with Some(color) and None.
#[derive(Debug)]
struct ItemColor<Color:Debug+Eq> {
  item: IndexType,
  color: Option<Color>,
}

/// Track where the intersection of an item and choice are.
#[derive(Debug)]
struct ItemChoice {
  item_id: IndexType,
  // the id within that item's remaining list.
  choice_id: IndexType,
}

#[derive(Clone,Debug)]
/// Which choice and its associated color satisfy this item?
struct ItemAlternative<Color:Debug+Eq> {
  choice_id: IndexType,
  color: Option<Color>,
}

pub struct ChoiceBuilder<'a, ItemName: Debug, Color:Debug+Eq> {
  parent: &'a mut DancingCells<ItemName, Color>,
  choice_id: IndexType,
  item_choices: Vec<ItemChoice>,
}

impl<'a, ItemName:Debug, Color:Debug+Eq> ChoiceBuilder<'a, ItemName, Color> {
  pub fn add(mut self, item_id: IndexType, color: Option<Color>) -> Self {
    self.parent.items[item_id as usize].choices
        .push(ItemAlternative{ choice_id: self.choice_id, color });
    self.item_choices.push(ItemChoice{ item_id, choice_id: self.choice_id});
    self
  }

  pub fn add_item(mut self, item_id: IndexType) -> Self {
    self.add(item_id, None)
  }

  pub fn add_colored_item(mut self, item_id: IndexType, color: Color) -> Self {
    self.add(item_id, Some(color))
  }

  pub fn build(mut self) {
    self.parent.choices.push(self.item_choices)
  }
}

#[derive(Debug)]
pub struct DancingCells<ItemName:Debug, Color:Debug+Eq> {
  items: Vec<ItemHeader<ItemName,Color>>,
  choices: Vec<Vec<ItemChoice>>,
  choices_per_item: IndexType,
}

impl <ItemName:Debug, Color:Clone+Copy+Debug+Eq> DancingCells<ItemName, Color> {
  pub fn new(items: IndexType, choices: IndexType, choices_per_item: IndexType)
             -> DancingCells<ItemName, Color> {
    let items = Vec::with_capacity(items as usize);
    let choices = Vec::with_capacity(choices as usize);
    DancingCells { items, choices, choices_per_item }
  }

  fn from_bounds<T: RangeBounds<IndexType>>(goal: T) -> Range<IndexType> {
    let start = match goal.start_bound() {
      Bound::Included(v) => *v,
      Bound::Excluded(v) => *v + 1,
      Bound::Unbounded => 0,
    };
    let end = match goal.end_bound() {
      Bound::Included(v) => *v + 1,
      Bound::Excluded(v) => *v,
      Bound::Unbounded => IndexType::max_value(),
    };
    start..end
  }

  pub fn add_item<T: RangeBounds<IndexType>>(&mut self, name: ItemName, goal: T) -> IndexType {
    let target = Self::from_bounds(goal);
    self.items.push(ItemHeader {
      name,
      target,
      choices: Vec::new()
    });
    self.items.len() as IndexType - 1
  }

  pub fn add_primary(&mut self, name: ItemName) -> IndexType {
    self.add_item(name, 1..2)
  }

  pub fn add_secondary(&mut self, name: ItemName) -> IndexType {
    self.add_item(name, 0..2)
  }

  pub fn add_colored_secondary(&mut self, name: ItemName) -> IndexType {
    self.add_item(name, 0..)
  }

  pub fn add_choice(&mut self) -> ChoiceBuilder<ItemName, Color> {
    let choice_id = self.choices.len() as IndexType;
    ChoiceBuilder { parent: self, choice_id, item_choices: Vec::new() }
  }

  pub fn solver(&self) -> Solver<'_, ItemName, Color> {
    let active_items = DancingVec::init(self.items.len() as IndexType);
    let item_choices = self.items.iter()
        .map(|h| DancingVec::init(h.choices.len() as IndexType))
        .collect::<Vec<_>>();
    let partial_answer = vec!{0; self.choices.len()};
    let item_counts = vec!{0; self.items.len()};
    Solver { parent: self, active_items, item_choices, item_counts, partial_answer }
  }
}

/// An object that accepts each solution as it is generated. The user should implement
/// an implementation that handles the solutions.
pub trait SolutionAcceptor<ItemName:Debug, Color:Debug+Eq> {
  /// The solution is represented by the count of how many times each option is selected.
  fn solution(&mut self, problem: &DancingCells<ItemName,Color>, solution: &[usize]);
}

#[derive(Debug)]
pub struct Solver<'a, ItemName:Debug, Color:Debug+Eq> {
  parent: &'a DancingCells<ItemName, Color>,
  /// Which items still need to be added to?
  active_items: DancingVec,
  /// For each item, which choices are still available?
  item_choices: Vec<DancingVec>,
  /// Current count of how many times each item has been satisfied
  item_counts: Vec<IndexType>,
  /// Current partial answer as a count of instances for each choice
  partial_answer: Vec<usize>,
}

impl<'a, ItemName:Debug, Color:Copy+Debug+Eq> Solver<'a, ItemName, Color> {
  fn find_best_item(&self) -> Option<IndexType> {
    let mut result = None;
    let mut lowest: Option<usize> = None;
    for item_id in self.active_items.iter() {
      let options = self.item_choices[item_id].len();
      if let Some(min) = lowest && min <= options {
        // nothing
      } else {
        result = Some(item_id as IndexType);
        lowest = Some(options);
      }
    }
    result
  }

  fn cover_current_item(&mut self, item: IndexType) {
    self.active_items.hide(item);
    // Get a list of choices that need to be hidden. We need to make a copy
    // so that we don't borrow self.item_choices, which we need to change in the loop.
    let remaining_choices: Vec<_> = self.item_choices[item as usize].iter()
        .map(|ic| self.parent.items[item as usize].choices[ic].choice_id)
        .collect();
    for choice_id in remaining_choices {
      for sib in &self.parent.choices[choice_id as usize] {
        if sib.item_id != item {
          self.item_choices[sib.item_id as usize].hide(sib.choice_id);
        }
      }
    }
  }

  fn uncover_current_item(&mut self, item: IndexType) {
    // Get a list of choices that need to be hidden. We need to make a copy
    // so that we don't borrow self.item_choices, which we need to change in the loop.
    let remaining_choices: Vec<_> = self.item_choices[item as usize].iter()
        .map(|ic| self.parent.items[item as usize].choices[ic].choice_id)
        .collect();
    for choice_id in remaining_choices {
      for sib in &self.parent.choices[choice_id as usize] {
        if sib.item_id != item {
          self.item_choices[sib.item_id as usize].unhide();
        }
      }
    }
    self.active_items.unhide();
  }

  fn cover_other_colors(&mut self, item: IndexType, color: Color) -> bool {
    // Get a list of choices that need to be removed. We need to make a copy
    // so that we don't borrow self.item_choices, which we need to change in the loop.
    let conflicting_choices: Vec<_> = self.item_choices[item as usize].iter()
        .filter(|&ic| self.parent.items[item as usize].choices[ic].color
            .is_some_and(|c| c != color))
        .map(|ic| self.parent.items[item as usize].choices[ic].choice_id)
        .collect();
    let mut result = true;
    for choice_id in conflicting_choices {
      for sib in &self.parent.choices[choice_id as usize] {
        self.item_choices[sib.item_id as usize].hide(sib.choice_id);
        result = result && !self.item_choices[sib.item_id as usize].is_empty()
      }
    }
    result
  }

  pub fn solve(&mut self, depth:IndexType,
               acceptor: & mut dyn SolutionAcceptor<ItemName, Color>) -> usize {
    let mut result = 0;
    if let Some(best_item) = self.find_best_item() {
      println!("Best item: {best_item} at depth {depth}");
      self.cover_current_item(best_item);

      // acceptor.solution(self.parent, &self.partial_answer)
    }
    result
  }
}

  /*

      let remaining_choices: Vec<_> = self.item_choices[item as usize].iter()
        .filter(|&ic| all_colors ||
            Self::color_incompatible(color, self.parent.items[item as usize].choices[ic].color))
        .collect();

  fn solve(&mut self, acceptor: &dyn Fn(&[IndexType])) -> usize {
    let mut count = 0;
    let mut picked_choices: Vec<IndexType> = Vec::with_capacity(self.items.len());
    if let Some(best_item) = self.find_best_item() {
      let mut saved_states = vec![SavedState{item: best_item, choice: 0}];
      while let Some(state) = saved_states.pop() {

      }
    }
    count
  }
*/

mod tests {
  use super::DancingCells;

  #[derive(Clone,Copy,Debug,Eq,PartialEq)]
  enum MiniColor {
    A, B, C,
  }

  #[derive(Debug)]
  enum MiniNames {
    P, Q, R, X, Y,
  }

  #[test]
  fn test_mini() {
    let mut dancing: DancingCells<MiniNames, MiniColor> =
        DancingCells::new(5, 5, 4);
    let p = dancing.add_primary(MiniNames::P);
    let q = dancing.add_primary(MiniNames::Q);
    let r = dancing.add_primary(MiniNames::R);
    let x = dancing.add_colored_secondary(MiniNames::X);
    let y = dancing.add_colored_secondary(MiniNames::Y);
    dancing.add_choice()
        .add_item(p).add_item(q)
        .add_colored_item(x, MiniColor::C).add_colored_item(y, MiniColor::A).build();
    dancing.add_choice()
        .add_item(p).add_item(r)
        .add_colored_item(x, MiniColor::A).add_colored_item(y, MiniColor::C).build();
    dancing.add_choice().add_item(p).add_colored_item(x, MiniColor::B).build();
    dancing.add_choice().add_item(q).add_colored_item(x, MiniColor::A).build();
    dancing.add_choice().add_item(r).add_colored_item(y, MiniColor::B).build();
    println!("{dancing:#?}");
    let mut solver = dancing.solver();
    println!("best = {:?}", solver.find_best_item());
  }
}