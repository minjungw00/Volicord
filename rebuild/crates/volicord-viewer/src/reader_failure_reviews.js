// Browser-local warning preferences keyed by canonical report identity.
const failureReviewPrefix = 'volicord:failure-warning:v1:';
const reportKey = /^[0-9a-f]{32}:[1-9][0-9]*:[0-9]+$/;
const workKey = /^[0-9a-f]{32}$/;
const maxReviewedReports = 2048;

function failureReviewKey(work) {
  const project = document.body.dataset.projectId;
  return workKey.test(project) && workKey.test(work) ? `${failureReviewPrefix}${project}:${work}` : null;
}

function reviewedFailures(key) {
  try {
    const entries = JSON.parse(localStorage.getItem(key) || '[]');
    return Array.isArray(entries) && entries.length <= maxReviewedReports
      ? new Set(entries.filter(value => typeof value === 'string' && reportKey.test(value))) : new Set();
  } catch {
    return new Set();
  }
}

function refreshFailureReviews(root = document) {
  const ko = document.documentElement.lang === 'ko';
  const cache = new Map();
  function state(work) {
    if (!cache.has(work)) {
      const key = failureReviewKey(work);
      cache.set(work, key ? reviewedFailures(key) : new Set());
    }
    return cache.get(work);
  }
  const keys = node => node.dataset.failureKeys.split(' ').filter(key => reportKey.test(key));
  for (const badge of root.querySelectorAll('[data-failure-work][data-failure-keys]')) {
    const confirmed = state(badge.dataset.failureWork);
    const count = keys(badge).filter(key => confirmed.has(key)).length;
    const remaining = Number(badge.dataset.unresolvedFailedReports) - count;
    badge.hidden = remaining === 0;
    badge.querySelector('[data-visible-failure-count]').textContent = String(remaining);
  }
  for (const group of root.querySelectorAll('[data-failure-notice-work]')) {
    const confirmed = state(group.dataset.failureNoticeWork);
    const references = keys(group);
    const notice = group.querySelector('.reading-warning');
    const heading = notice.querySelector(':scope > strong');
    const message = notice.querySelector(':scope > p');
    const summary = group.querySelector('.notice-report-picker > summary');
    notice.dataset.originalTitle ??= heading.textContent;
    notice.dataset.originalMessage ??= message.textContent;
    notice.dataset.originalSeverity ??= notice.dataset.severity;
    const all = references.length > 0 && references.every(key => confirmed.has(key));
    notice.dataset.warning = all ? 'failure-reviewed' : 'failure';
    notice.dataset.severity = all ? 'note' : notice.dataset.originalSeverity;
    heading.textContent = all ? (ko ? '확인한 실패 보고' : 'Reviewed failure reports') : notice.dataset.originalTitle;
    notice.setAttribute('aria-label', heading.textContent);
    message.textContent = all
      ? (ko ? '이 브라우저에서 이 보고들의 경고를 숨겼습니다. 실패 기록과 재검증 상태는 원문에서 확인할 수 있습니다.'
        : 'Warnings for these reports are hidden in this browser. Their original outcomes and retest status remain available.')
      : notice.dataset.originalMessage;
    if (summary) summary.textContent = all
      ? (ko ? '확인 기록 및 경고 복원' : 'Review reports or restore warnings')
      : (ko ? '실패 보고 확인' : 'Inspect failed reports');
    for (const button of group.querySelectorAll('button[data-failure-review]')) {
      const hidden = confirmed.has(button.dataset.failureReview);
      button.hidden = false;
      button.textContent = hidden ? (ko ? '경고 다시 표시' : 'Restore warning')
        : (ko ? '보고 확인 후 경고 숨기기' : 'Mark reviewed and hide warning');
    }
    const help = group.querySelector('[data-failure-review-help]');
    if (help) help.hidden = all;
  }
}

function mountFailureReviews(lifetime) {
  if (document.body.dataset.viewerMode !== 'live') return;
  refreshFailureReviews();
  lifetime.on(window, 'storage', event => {
    if (event.key === null || event.key.startsWith(failureReviewPrefix)) refreshFailureReviews();
  });
  lifetime.on(document, 'click', event => {
    const button = event.target.closest?.('button[data-failure-review]');
    const group = button?.closest('[data-failure-notice-work]');
    const report = button?.dataset.failureReview;
    if (!group || !reportKey.test(report) || !group.dataset.failureKeys.split(' ').includes(report)) return;
    const key = failureReviewKey(group.dataset.failureNoticeWork);
    if (!key) return;
    const reviewed = reviewedFailures(key);
    const restore = reviewed.delete(report);
    const status = group.querySelector('[data-failure-review-status]');
    const ko = document.documentElement.lang === 'ko';
    try {
      if (!restore) {
        if (reviewed.size >= maxReviewedReports) throw new Error('review limit');
        reviewed.add(report);
      }
      if (reviewed.size) localStorage.setItem(key, JSON.stringify([...reviewed]));
      else localStorage.removeItem(key);
    } catch {
      status.textContent = ko ? '이 브라우저에 선택을 저장하지 못했습니다.' : 'Could not save the change in this browser.';
      return;
    }
    refreshFailureReviews();
    status.textContent = restore ? (ko ? '경고가 다시 표시됩니다.' : 'Warning restored.')
      : (ko ? '이 보고의 경고를 숨겼습니다.' : 'Warning for this report hidden.');
  });
}
