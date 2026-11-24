use std::{future::Future, pin::Pin, time::Instant};

use launcher_api::{
    ApiError, AppContent, AppSession, ContentCategory, ContentFile, ContentFileBatch, ContentFiles,
    ContentFingerprints, ContentKind, ContentPage, ContentProjectDetails, ContentProjects,
    ContentQuery, ContentSearch, ContentTarget, ErrorCode, Pack, PackFiles, PackOffer,
    PackReleases, PackSource,
};

use super::{log_failure, Auth, Offered, OFFERS_FRESH_FOR};
use crate::{error::AuthError, membership::Membership, uuid::plain_uuid};

impl Auth {
    /// Every pack the app offers to the player. What the app said serves again for ten minutes, to the account it was said to and while the app thinks the same of it: another account, or a changed membership, asks the app anew. A second asker waits for the answer under way, and a failure is not kept.
    pub async fn packs(&self) -> Result<Vec<PackOffer>, ApiError> {
        let mut offered = self.offered.lock().await;
        let asking = self.offered_to().await;
        if let Some(kept) = offered.as_ref() {
            if Some(&kept.to) == asking.as_ref() && kept.at.elapsed() < OFFERS_FRESH_FOR {
                return Ok(kept.offers.clone());
            }
        }
        *offered = None;
        let offers = self
            .ask_app(|token| async move { self.api.packs(&token).await })
            .await?;
        if let Some(to) = self
            .offered_to()
            .await
            .filter(|now| Some(now) == asking.as_ref())
        {
            *offered = Some(Offered {
                to,
                at: Instant::now(),
                offers: offers.clone(),
            });
        }
        Ok(offers)
    }

    async fn offered_to(&self) -> Option<(String, Membership)> {
        let session = self.session.read().await;
        session
            .as_ref()
            .map(|session| (session.owner(), session.profile.membership))
    }

    /// One page of the releases of the pack with this slug the player can install, newest first. `page` counts from 0.
    pub async fn pack_releases(
        &self,
        slug: &str,
        page: u32,
        limit: u32,
    ) -> Result<PackReleases, ApiError> {
        self.ask_app(|token| async move { self.api.pack_releases(&token, slug, page, limit).await })
            .await
    }

    async fn app_token_for_a_call(&self) -> Result<(String, String), ApiError> {
        match self.app_access().await {
            Ok(Some(access)) => Ok(access),
            Ok(None) => Err(match self.membership().await {
                Some(Membership::NotAMember) => turned_away(ErrorCode::NotAMember),
                Some(Membership::Banned) => turned_away(ErrorCode::Banned),
                _ => ApiError::NoSession,
            }),
            Err(error) if error.invalidates_stored_token() => {
                Err(ApiError::SignedOut { code: None })
            }
            Err(AuthError::UpdateRequired) => Err(ApiError::UpdateRequired),
            Err(_) => Err(ApiError::NoSession),
        }
    }

    pub(super) async fn ask_app<T, F, Asked>(&self, ask: F) -> Result<T, ApiError>
    where
        F: Fn(String) -> Asked + Send + Sync,
        Asked: Future<Output = Result<T, ApiError>> + Send,
    {
        let (token, owner) = self.app_token_for_a_call().await?;
        let (owner, answer) = match ask(token.clone()).await {
            Err(error)
                if matches!(
                    error.code(),
                    Some(
                        ErrorCode::AuthRequired | ErrorCode::TokenExpired | ErrorCode::InvalidToken
                    )
                ) =>
            {
                self.drop_app_token(&token).await;
                let (token, owner) = self.app_token_for_a_call().await?;
                (owner, ask(token).await)
            }
            answer => (owner, answer),
        };

        let verdict = match answer.as_ref().err().and_then(ApiError::code) {
            Some(ErrorCode::NotAMember) => Some(Membership::NotAMember),
            Some(ErrorCode::Banned) => Some(Membership::Banned),
            _ => None,
        };
        if let Some(verdict) = verdict {
            self.turn_away(&owner, verdict).await;
        }
        answer
    }

    /// The app turned the player away during a call: the app session ends, the verdict is kept, and the player stays signed in.
    pub(super) async fn turn_away(&self, uuid: &str, verdict: Membership) {
        let turned = {
            let mut session = self.session.write().await;
            session
                .as_mut()
                .filter(|session| session.owner() == plain_uuid(uuid))
                .map(|session| {
                    session.app = None;
                    session.profile.membership = verdict;
                    session.profile.app_reachable = true;
                    session.profile.clone()
                })
        };
        self.remember(uuid, verdict).await;
        if let Some(profile) = turned {
            log::info!("the app turned {} away ({verdict:?})", profile.name);
            self.publish(Some(verdict));
        }
    }

    async fn drop_app_token(&self, refused: &str) {
        let mut session = self.session.write().await;
        let Some(session) = session.as_mut() else {
            return;
        };
        if session
            .app
            .as_ref()
            .is_some_and(|app| app.access_token == refused)
        {
            session.app = None;
        }
    }
}

/// The answer the app gives a player it turned away, made here so the app is not asked for it again.
pub(super) fn turned_away(code: ErrorCode) -> ApiError {
    ApiError::Refused {
        status: 403,
        code: Some(code),
        message: match code {
            ErrorCode::Banned => "This player is banned from Createrington".into(),
            _ => "This Minecraft account is not a Createrington member".into(),
        },
        retry_after: None,
    }
}

impl AppSession for Auth {
    fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
        Box::pin(async move {
            self.app_access_token()
                .await
                .inspect_err(|error| log_failure("the app session for a download", error))
                .ok()
                .flatten()
        })
    }

    fn refused<'a>(&'a self, bearer: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(self.drop_app_token(bearer))
    }
}

impl PackSource for Auth {
    async fn latest_pack(&self, slug: &str) -> Result<Pack, ApiError> {
        self.ask_app(|token| async move { self.api.latest_pack(&token, slug).await })
            .await
    }

    async fn pack_release(&self, slug: &str, version: &str) -> Result<Option<Pack>, ApiError> {
        self.ask_app(|token| async move { self.api.pack_release(&token, slug, version).await })
            .await
    }

    async fn resolve_pack_files(&self, file_ids: &[u64]) -> Result<PackFiles, ApiError> {
        self.ask_app(|token| async move { self.api.resolve_pack_files(&token, file_ids).await })
            .await
    }
}

impl AppContent for Auth {
    async fn search_content(&self, query: &ContentQuery) -> Result<ContentSearch, ApiError> {
        self.ask_app(|token| async move { self.api.search_content(&token, query).await })
            .await
    }

    async fn content_projects(&self, project_ids: &[u64]) -> Result<ContentProjects, ApiError> {
        self.ask_app(|token| async move { self.api.content_projects(&token, project_ids).await })
            .await
    }

    async fn content_files(
        &self,
        project_id: u64,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ApiError> {
        self.ask_app(|token| async move {
            self.api
                .content_files(&token, project_id, target, page)
                .await
        })
        .await
    }

    async fn content_file(&self, file_id: u64) -> Result<ContentFile, ApiError> {
        self.ask_app(|token| async move { self.api.content_file(&token, file_id).await })
            .await
    }

    async fn content_files_by_id(&self, file_ids: &[u64]) -> Result<ContentFileBatch, ApiError> {
        self.ask_app(|token| async move { self.api.content_files_by_id(&token, file_ids).await })
            .await
    }

    async fn content_project(&self, project_id: u64) -> Result<ContentProjectDetails, ApiError> {
        self.ask_app(|token| async move { self.api.content_project(&token, project_id).await })
            .await
    }

    async fn content_changelog(
        &self,
        project_id: u64,
        file_id: u64,
    ) -> Result<Option<String>, ApiError> {
        self.ask_app(|token| async move {
            self.api
                .content_changelog(&token, project_id, file_id)
                .await
        })
        .await
    }

    async fn identify_fingerprints(
        &self,
        fingerprints: &[u32],
    ) -> Result<ContentFingerprints, ApiError> {
        self.ask_app(
            |token| async move { self.api.identify_fingerprints(&token, fingerprints).await },
        )
        .await
    }

    async fn content_categories(
        &self,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        self.ask_app(|token| async move { self.api.content_categories(&token, kind).await })
            .await
    }
}
