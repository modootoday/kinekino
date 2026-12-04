use crate::{
    application::api::ApiError,
    domain::segment_subject::{SegmentSubjectReceipt, SegmentSubjectRequest},
};

pub trait SubjectSegmentationPort {
    fn segment(&self, request: &SegmentSubjectRequest) -> Result<SegmentSubjectReceipt, ApiError>;
}
