use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::AppError;
use crate::nexus::models::{
    deserialize_u64_from_str_or_int, DonationPointsEntry, GraphQlModSummaryItem, GraphQlResponse,
    ModEndorserItem, ModEndorsersPage, MonthlyAnalyticsData, MonthlyAnalyticsPoint,
    MonthlyModBreakdown, MonthlyModBreakdownNode,
};
use crate::nexus::NexusClient;

#[derive(Serialize)]
struct GraphQlPayload<'a> {
    query: &'a str,
    variables: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsByMonthResp {
    user: Option<AnalyticsUserNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsUserNode {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    unique_mod_downloads: u64,
    #[serde(default)]
    kudos: i64,
    #[serde(default)]
    posts: i64,
    #[serde(default)]
    dp_opted_in: bool,
    #[serde(default)]
    mod_analytics_by_month: Option<AnalyticsByMonthConn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsByMonthConn {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    total_unique_downloads: u64,
    #[serde(default)]
    nodes: Vec<MonthlyAnalyticsPoint>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsForMonthResp {
    user: Option<AnalyticsForMonthUser>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsForMonthUser {
    mod_analytics_for_month: Option<AnalyticsForMonthConn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsForMonthConn {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    total_unique_downloads: u64,
    #[serde(default)]
    nodes: Vec<AnalyticsForMonthNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsForMonthNode {
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    total_downloads: u64,
    #[serde(default, deserialize_with = "deserialize_u64_from_str_or_int")]
    unique_downloads: u64,
    #[serde(rename = "mod", default)]
    mod_item: AnalyticsModRef,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsModRef {
    #[serde(default)]
    mod_id: u64,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserMonthlySummaryResp {
    user_monthly_summary: Option<UserMonthlySummaryConn>,
}

#[derive(Deserialize)]
struct UserMonthlySummaryConn {
    #[serde(default)]
    entries: Vec<DonationPointsEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModEndorsersResp {
    mod_endorsers: Option<ModEndorsersConn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModEndorsersConn {
    #[serde(default)]
    edges: Vec<ModEndorserEdge>,
    #[serde(default)]
    page_info: ModEndorsersPageInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModEndorserEdge {
    endorsed_at: String,
    node: ModEndorserMember,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModEndorserMember {
    member_id: u64,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModEndorsersPageInfo {
    #[serde(default)]
    has_next_page: bool,
    #[serde(default)]
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
struct GraphQlModsResp {
    mods: Option<GraphQlModsConn>,
}

#[derive(Deserialize)]
struct GraphQlModsConn {
    #[serde(default)]
    nodes: Vec<GraphQlModSummaryItem>,
}

impl NexusClient {
    async fn graphql<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: serde_json::Value,
    ) -> Result<T, AppError> {
        let url = self.v2_graphql_url().to_string();
        let payload = GraphQlPayload { query, variables };
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&payload))
            .await?;
        let parsed: GraphQlResponse<T> = Self::parse_json(resp).await?;
        if !parsed.errors.is_empty() {
            let msgs: Vec<String> = parsed.errors.into_iter().map(|e| e.message).collect();
            return Err(AppError::Upstream {
                status: 200,
                detail: msgs.join("; "),
            });
        }
        parsed.data.ok_or_else(|| {
            AppError::Parse("GraphQL response contained neither data nor errors".into())
        })
    }

    pub async fn get_monthly_analytics(
        &self,
        user_id: u64,
        page: u32,
        page_size: u32,
    ) -> Result<MonthlyAnalyticsData, AppError> {
        const QUERY: &str = r#"
            query($userId: Int!, $page: Int!, $pageSize: Int!) {
              user(id: $userId) {
                uniqueModDownloads
                kudos
                posts
                dpOptedIn
                modAnalyticsByMonth(page: $page, pageSize: $pageSize) {
                  totalDownloads
                  totalUniqueDownloads
                  nodes { year month totalDownloads uniqueDownloads }
                }
              }
            }
        "#;
        let data: AnalyticsByMonthResp = self
            .graphql(
                QUERY,
                json!({ "userId": user_id as i64, "page": page, "pageSize": page_size }),
            )
            .await?;
        let user = data
            .user
            .ok_or_else(|| AppError::NotFound(format!("User {user_id} not found in GraphQL")))?;
        let conn = user.mod_analytics_by_month.unwrap_or(AnalyticsByMonthConn {
            total_downloads: 0,
            total_unique_downloads: 0,
            nodes: Vec::new(),
        });
        Ok(MonthlyAnalyticsData {
            unique_mod_downloads: user.unique_mod_downloads,
            kudos: user.kudos,
            posts: user.posts,
            dp_opted_in: user.dp_opted_in,
            total_downloads: conn.total_downloads,
            total_unique_downloads: conn.total_unique_downloads,
            months: conn.nodes,
        })
    }

    pub async fn get_monthly_mod_breakdown(
        &self,
        user_id: u64,
        year: i32,
        month: i32,
    ) -> Result<MonthlyModBreakdown, AppError> {
        const QUERY: &str = r#"
            query($userId: Int!, $year: Int!, $month: Int!) {
              user(id: $userId) {
                modAnalyticsForMonth(year: $year, month: $month, page: 1, pageSize: 100) {
                  totalDownloads
                  totalUniqueDownloads
                  nodes { totalDownloads uniqueDownloads mod { modId name } }
                }
              }
            }
        "#;
        let data: AnalyticsForMonthResp = self
            .graphql(
                QUERY,
                json!({ "userId": user_id as i64, "year": year, "month": month }),
            )
            .await?;
        let conn =
            data.user
                .and_then(|u| u.mod_analytics_for_month)
                .unwrap_or(AnalyticsForMonthConn {
                    total_downloads: 0,
                    total_unique_downloads: 0,
                    nodes: Vec::new(),
                });
        Ok(MonthlyModBreakdown {
            total_downloads: conn.total_downloads,
            total_unique_downloads: conn.total_unique_downloads,
            nodes: conn
                .nodes
                .into_iter()
                .map(|n| MonthlyModBreakdownNode {
                    total_downloads: n.total_downloads,
                    unique_downloads: n.unique_downloads,
                    mod_id: n.mod_item.mod_id,
                    mod_name: n.mod_item.name,
                })
                .collect(),
        })
    }

    pub async fn get_donation_points_summary(
        &self,
        user_id: u64,
    ) -> Result<Vec<DonationPointsEntry>, AppError> {
        const QUERY: &str = r#"
            query($accountId: Int!) {
              userMonthlySummary(accountId: $accountId) {
                entries { year month reportType value modCount modValue }
              }
            }
        "#;
        let data: UserMonthlySummaryResp = self
            .graphql(QUERY, json!({ "accountId": user_id as i64 }))
            .await?;
        Ok(data
            .user_monthly_summary
            .map(|s| s.entries)
            .unwrap_or_default())
    }

    pub async fn get_mod_endorsers(
        &self,
        mod_uid: &str,
        first: u32,
        after: Option<String>,
    ) -> Result<ModEndorsersPage, AppError> {
        const QUERY: &str = r#"
            query($modUid: ID!, $first: Int!, $after: String) {
              modEndorsers(modUid: $modUid, first: $first, after: $after) {
                edges { endorsedAt node { memberId name } }
                pageInfo { hasNextPage endCursor }
              }
            }
        "#;
        let data: ModEndorsersResp = self
            .graphql(
                QUERY,
                json!({ "modUid": mod_uid, "first": first.min(100), "after": after }),
            )
            .await?;
        let conn = data.mod_endorsers.unwrap_or(ModEndorsersConn {
            edges: Vec::new(),
            page_info: ModEndorsersPageInfo::default(),
        });
        Ok(ModEndorsersPage {
            items: conn
                .edges
                .into_iter()
                .map(|e| ModEndorserItem {
                    endorsed_at: e.endorsed_at,
                    member_id: e.node.member_id,
                    name: e.node.name,
                })
                .collect(),
            has_next_page: conn.page_info.has_next_page,
            end_cursor: conn.page_info.end_cursor,
        })
    }

    pub async fn get_uploader_mod_summaries(
        &self,
        user_id: u64,
    ) -> Result<Vec<GraphQlModSummaryItem>, AppError> {
        const QUERY: &str = r#"
            query($uploaderId: String!) {
              mods(
                filter: { uploaderId: [{ value: $uploaderId, op: EQUALS }] }
                viewUploaderHidden: true
                count: 100
              ) {
                nodes { uid modId summary version }
              }
            }
        "#;
        let data: GraphQlModsResp = self
            .graphql(QUERY, json!({ "uploaderId": user_id.to_string() }))
            .await?;
        Ok(data.mods.map(|m| m.nodes).unwrap_or_default())
    }
}
