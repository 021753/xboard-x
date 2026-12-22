/** 为 Promise 增加超时，避免后端挂起导致界面卡死 */
export function withTimeout<T>(
  promise: Promise<T>,
  ms: number,
  message = '操作超时',
): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => {
      const task = promise as Promise<T> & { cancel?: () => Promise<void> }
      if (task.cancel) {
        void task.cancel().catch(console.error)
        reject(new Error(message + '，已请求取消，请核对写入结果'))
      } else reject(new Error(message))
    }, ms)
    promise
      .then((v) => {
        clearTimeout(timer)
        resolve(v)
      })
      .catch((e) => {
        clearTimeout(timer)
        reject(e)
      })
  })
}
