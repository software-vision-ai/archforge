use archforge_mof::{ClassId, Reflect, Slabs};

use super::classes::*;
use super::meta::*;

#[derive(Debug, Default, Clone)]
pub struct CoreSlabs {
    pub models: Vec<ModelObj>,
    pub folders: Vec<FolderObj>,
    pub comments: Vec<CommentObj>,
    pub tags: Vec<TagObj>,
    pub links: Vec<LinkObj>,
    pub skills: Vec<SkillObj>,
}

fn push<T: Default>(v: &mut Vec<T>) -> Option<u32> {
    let slot = u32::try_from(v.len()).ok()?;
    v.push(T::default());
    Some(slot)
}

fn at<T: Reflect>(v: &[T], slot: u32) -> Option<&dyn Reflect> {
    v.get(slot as usize).map(|o| o as &dyn Reflect)
}

fn at_mut<T: Reflect>(v: &mut [T], slot: u32) -> Option<&mut dyn Reflect> {
    v.get_mut(slot as usize).map(|o| o as &mut dyn Reflect)
}

impl Slabs for CoreSlabs {
    fn create(&mut self, class: ClassId) -> Option<u32> {
        match class {
            MODEL => push(&mut self.models),
            FOLDER => push(&mut self.folders),
            COMMENT => push(&mut self.comments),
            TAG => push(&mut self.tags),
            LINK => push(&mut self.links),
            SKILL => push(&mut self.skills),
            _ => None,
        }
    }
    fn object(&self, class: ClassId, slot: u32) -> Option<&dyn Reflect> {
        match class {
            MODEL => at(&self.models, slot),
            FOLDER => at(&self.folders, slot),
            COMMENT => at(&self.comments, slot),
            TAG => at(&self.tags, slot),
            LINK => at(&self.links, slot),
            SKILL => at(&self.skills, slot),
            _ => None,
        }
    }
    fn object_mut(&mut self, class: ClassId, slot: u32) -> Option<&mut dyn Reflect> {
        match class {
            MODEL => at_mut(&mut self.models, slot),
            FOLDER => at_mut(&mut self.folders, slot),
            COMMENT => at_mut(&mut self.comments, slot),
            TAG => at_mut(&mut self.tags, slot),
            LINK => at_mut(&mut self.links, slot),
            SKILL => at_mut(&mut self.skills, slot),
            _ => None,
        }
    }
    fn bytes(&self) -> usize {
        0usize
            .saturating_add(self.models.capacity().saturating_mul(size_of::<ModelObj>()))
            .saturating_add(self.folders.capacity().saturating_mul(size_of::<FolderObj>()))
            .saturating_add(self.comments.capacity().saturating_mul(size_of::<CommentObj>()))
            .saturating_add(self.tags.capacity().saturating_mul(size_of::<TagObj>()))
            .saturating_add(self.links.capacity().saturating_mul(size_of::<LinkObj>()))
            .saturating_add(self.skills.capacity().saturating_mul(size_of::<SkillObj>()))
    }
    fn duplicate(&self) -> Box<dyn Slabs> {
        Box::new(self.clone())
    }
}
