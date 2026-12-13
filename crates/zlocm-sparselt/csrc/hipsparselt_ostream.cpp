/* ************************************************************************
 * Copyright (c) 2022-2023 Advanced Micro Devices, Inc.
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
 * THE SOFTWARE.
 *
 * ************************************************************************ */

// The C++ part of hipSPARSELt's API, as ROCm 7.2.4's libhipsparselt exports it: hipsparselt_internal_ostream (its
// logging stream, projects/hipsparselt/library/src/include/hipsparselt_ostream.hpp and src/hipsparselt_ostream.cpp),
// hipsparselt_abort, and the string conversions of src/auxiliary.cpp and src/include/activation.hpp. The class is
// ROCm's, with the members its exported functions use; its inline stream operators, which no exported function
// takes, are left out (they are instantiated in the code that uses them).

#include <condition_variable>
#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <fcntl.h>
#include <future>
#include <iostream>
#include <map>
#include <memory>
#include <mutex>
#include <queue>
#include <sstream>
#include <string>
#include <sys/stat.h>
#include <sys/types.h>
#include <thread>
#include <type_traits>
#include <unistd.h>

#define HIPSPARSELT_EXPORT __attribute__((visibility("default")))

// hipsparselt.h's compute types (hipsparseLtComputetype_t).
typedef enum
{
    HIPSPARSELT_COMPUTE_16F       = 0,
    HIPSPARSELT_COMPUTE_32I       = 1,
    HIPSPARSELT_COMPUTE_32F       = 2,
    HIPSPARSELT_COMPUTE_TF32      = 3,
    HIPSPARSELT_COMPUTE_TF32_FAST = 4,
} hipsparseLtComputetype_t;

// include/activation.hpp
enum class hipsparselt_activation_type
{
    none = 0,
    abs,
    clippedrelu,
    gelu,
    leakyrelu,
    relu,
    sigmoid,
    tanh,
    all,
    exp,
};

static void hipsparselt_abort_once [[noreturn]] ();

extern "C" HIPSPARSELT_EXPORT void hipsparselt_abort() __attribute__((__noreturn__));

// include/hipsparselt_ostream.hpp
class HIPSPARSELT_EXPORT hipsparselt_internal_ostream
{
    // The worker that writes to one file (device and inode), on a thread of its own.
    class worker
    {
        class task_t
        {
            std::string        m_str;
            std::promise<void> m_promise;

        public:
            task_t(std::string&& str, std::promise<void>&& promise)
                : m_str(std::move(str))
                , m_promise(std::move(promise))
            {
            }

            void set_value()
            {
                m_promise.set_value();
            }

            size_t size() const
            {
                return m_str.size();
            }

            const char* data() const
            {
                return m_str.data();
            }
        };

        FILE*                   m_file = nullptr;
        std::thread             m_thread;
        std::condition_variable m_cond;
        std::mutex              m_mutex;
        std::queue<task_t>      m_queue;

        void thread_function();

    public:
        explicit worker(int fd);
        void send(std::string);
        ~worker();
    };

    struct file_id_t
    {
        dev_t st_dev;
        ino_t st_ino;
    };

    struct file_id_less
    {
        bool operator()(const file_id_t& lhs, const file_id_t& rhs) const
        {
            return lhs.st_ino < rhs.st_ino || (lhs.st_ino == rhs.st_ino && lhs.st_dev < rhs.st_dev);
        }
    };

    static auto& worker_map()
    {
        static std::map<file_id_t, std::shared_ptr<worker>, file_id_less> file_id_to_worker_map;
        return file_id_to_worker_map;
    }

    static auto& worker_map_mutex()
    {
        static std::recursive_mutex map_mutex;
        return map_mutex;
    }

    std::ostringstream      m_os;
    std::shared_ptr<worker> m_worker_ptr;
    bool                    m_yaml = false;

    static std::shared_ptr<worker> get_worker(int fd);

public:
    hipsparselt_internal_ostream() = default;
    explicit hipsparselt_internal_ostream(int fd);
    explicit hipsparselt_internal_ostream(const char* filename);

    static void clear_workers();

    void clear()
    {
        m_os.clear();
        m_os.str({});
    }

    void flush();

    virtual ~hipsparselt_internal_ostream();

    static hipsparselt_internal_ostream& cout()
    {
        thread_local hipsparselt_internal_ostream t_cout{STDOUT_FILENO};
        return t_cout;
    }

    static hipsparselt_internal_ostream& cerr()
    {
        thread_local hipsparselt_internal_ostream t_cerr{STDERR_FILENO};
        return t_cerr;
    }

    friend void hipsparselt_abort_once();

    static std::ostream& yaml_on(std::ostream& os);
    static std::ostream& yaml_off(std::ostream& os);
};

// src/hipsparselt_ostream.cpp

static void hipsparselt_abort_once()
{
    signal(SIGALRM, SIG_DFL);
    signal(SIGABRT, SIG_DFL);
    sigset_t set[1];
    sigemptyset(set);
    sigaddset(set, SIGALRM);
    sigaddset(set, SIGABRT);
    sigprocmask(SIG_UNBLOCK, set, nullptr);
    // Timeout in case of deadlock
    alarm(5);
    hipsparselt_internal_ostream::clear_workers();
    fflush(NULL);
    std::abort();
}

// Aborts after flushing every stream; the first of several threads wins.
extern "C" void hipsparselt_abort()
{
    static int once = (hipsparselt_abort_once(), 0);
    (void)once;
    __builtin_unreachable(); // hipsparselt_abort_once does not return
}

std::shared_ptr<hipsparselt_internal_ostream::worker> hipsparselt_internal_ostream::get_worker(int fd)
{
    if(fd == -1)
        return nullptr;

    union
    {
        struct stat statbuf;
        file_id_t   file_id;
    };

    static_assert(std::is_standard_layout<file_id_t>{} && std::is_standard_layout<struct stat>{}
                      && offsetof(file_id_t, st_dev) == 0 && offsetof(struct stat, st_dev) == 0
                      && offsetof(file_id_t, st_ino) == offsetof(struct stat, st_ino)
                      && std::is_same<decltype(file_id_t::st_dev), decltype(stat::st_dev)>{}
                      && std::is_same<decltype(file_id_t::st_ino), decltype(stat::st_ino)>{},
                  "struct stat and file_id_t are not layout-compatible");

    if(fstat(fd, &statbuf))
    {
        perror("Error executing fstat()");
        return nullptr;
    }

    std::lock_guard<std::recursive_mutex> lock(worker_map_mutex());
    auto& worker_ptr = worker_map().emplace(file_id, nullptr).first->second;
    if(!worker_ptr)
        worker_ptr = std::make_shared<worker>(fd);
    return worker_ptr;
}

hipsparselt_internal_ostream::hipsparselt_internal_ostream(int fd)
    : m_worker_ptr(get_worker(fd))
{
    if(!m_worker_ptr)
    {
        std::cerr << "Error: Bad file descriptor " << fd << std::endl;
        hipsparselt_abort();
    }
}

hipsparselt_internal_ostream::hipsparselt_internal_ostream(const char* filename)
{
    int fd       = open(filename, O_WRONLY | O_CREAT | O_TRUNC | O_APPEND | O_CLOEXEC, 0644);
    m_worker_ptr = get_worker(fd);
    if(!m_worker_ptr)
    {
        std::cerr << "Cannot open " << filename << std::endl;
        hipsparselt_abort();
    }
    close(fd);
}

hipsparselt_internal_ostream::~hipsparselt_internal_ostream()
{
    flush();
}

void hipsparselt_internal_ostream::flush()
{
    if(m_worker_ptr)
    {
        auto str = m_os.str();
        // Empty string buffers kill the worker thread, so they are not flushed here
        if(str.size())
            m_worker_ptr->send(std::move(str));
        clear();
    }
}

void hipsparselt_internal_ostream::clear_workers()
{
    std::lock_guard<std::recursive_mutex> lock(worker_map_mutex());
    worker_map().clear();
}

// YAML manipulators (only used for their addresses)
std::ostream& hipsparselt_internal_ostream::yaml_on(std::ostream& os)
{
    return os;
}

std::ostream& hipsparselt_internal_ostream::yaml_off(std::ostream& os)
{
    return os;
}

// Sends a string to the worker thread and waits for it to be written; an empty one makes the thread exit.
void hipsparselt_internal_ostream::worker::send(std::string str)
{
    std::promise<void> promise;
    auto               future = promise.get_future();
    task_t             worker_task(std::move(str), std::move(promise));
    {
        std::lock_guard<std::mutex> lock(m_mutex);
        m_queue.push(std::move(worker_task));
        m_cond.notify_one();
    }
    future.get();
}

void hipsparselt_internal_ostream::worker::thread_function()
{
    clearerr(m_file);
    std::unique_lock<std::mutex> lock(m_mutex);
    while(true)
    {
        m_cond.wait(lock, [&] { return !m_queue.empty(); });
        task_t task = std::move(m_queue.front());
        m_queue.pop();
        lock.unlock();
        if(!task.size())
        {
            task.set_value();
            break;
        }
        fwrite(task.data(), 1, task.size(), m_file);
        if(ferror(m_file) || fflush(m_file))
        {
            perror("Error writing log file");
            task.set_value();
            break;
        }
        task.set_value();
        lock.lock();
    }
}

hipsparselt_internal_ostream::worker::worker(int fd)
{
    fd = fcntl(fd, F_DUPFD_CLOEXEC, 0);
    if(fd == -1 || !(m_file = fdopen(fd, "a")))
    {
        perror("fdopen() error");
        hipsparselt_abort();
    }
    m_thread = std::thread([=] { thread_function(); });
    m_thread.detach();
}

hipsparselt_internal_ostream::worker::~worker()
{
    send({});
    if(m_file)
        fclose(m_file);
}

// hipSPARSELt's own code writes through hipsparselt_cout and hipsparselt_cerr (in ROCm's library, the functions
// that log); their thread-local streams are hipSPARSELt's exports too, so this file refers to them.
__attribute__((visibility("hidden"), used)) void zlocm_hipsparselt_streams(bool err)
{
    (err ? hipsparselt_internal_ostream::cerr() : hipsparselt_internal_ostream::cout()).flush();
}

// The standard library's code for the worker queue and map, which ROCm's library exports out of line (its compiler
// left them so) and a compiler may inline: instantiated here (access checks do not apply to explicit instantiations).
#define ZLOCM_TASK hipsparselt_internal_ostream::worker::task_t
#define ZLOCM_ID hipsparselt_internal_ostream::file_id_t
#define ZLOCM_TREE                                                                                                  \
    std::_Rb_tree<ZLOCM_ID,                                                                                         \
                  std::pair<const ZLOCM_ID, std::shared_ptr<hipsparselt_internal_ostream::worker>>,                 \
                  std::_Select1st<std::pair<const ZLOCM_ID, std::shared_ptr<hipsparselt_internal_ostream::worker>>>, \
                  hipsparselt_internal_ostream::file_id_less>
template void std::_Deque_base<ZLOCM_TASK, std::allocator<ZLOCM_TASK>>::_M_initialize_map(size_t);
template void std::deque<ZLOCM_TASK>::_M_push_back_aux<ZLOCM_TASK>(ZLOCM_TASK&&);
template void std::deque<ZLOCM_TASK>::_M_destroy_data_aux(std::deque<ZLOCM_TASK>::iterator,
                                                          std::deque<ZLOCM_TASK>::iterator);
template ZLOCM_TREE::iterator ZLOCM_TREE::_M_emplace_hint_unique<ZLOCM_ID&, std::nullptr_t>(ZLOCM_TREE::const_iterator,
                                                                                           ZLOCM_ID&,
                                                                                           std::nullptr_t&&);
template std::pair<std::_Rb_tree_node_base*, std::_Rb_tree_node_base*>
    ZLOCM_TREE::_M_get_insert_hint_unique_pos(ZLOCM_TREE::const_iterator, const ZLOCM_ID&);
template void ZLOCM_TREE::_M_erase(
    std::_Rb_tree_node<std::pair<const ZLOCM_ID, std::shared_ptr<hipsparselt_internal_ostream::worker>>>*);

// src/auxiliary.cpp

HIPSPARSELT_EXPORT hipsparseLtComputetype_t string_to_hipsparselt_computetype(const std::string& value)
{
    return value == "f32_r" || value == "s" ? HIPSPARSELT_COMPUTE_32F
           : value == "i32_r"               ? HIPSPARSELT_COMPUTE_32I
           : value == "f16_r" || value == "h" ? HIPSPARSELT_COMPUTE_16F
           : value == "tf32_r"              ? HIPSPARSELT_COMPUTE_TF32
           : value == "tf32f_r"             ? HIPSPARSELT_COMPUTE_TF32_FAST
                                            : static_cast<hipsparseLtComputetype_t>(-1);
}

HIPSPARSELT_EXPORT hipsparselt_activation_type string_to_hipsparselt_activation_type(const std::string& value)
{
    return value == "none"          ? hipsparselt_activation_type::none
           : value == "abs"         ? hipsparselt_activation_type::abs
           : value == "clippedrelu" ? hipsparselt_activation_type::clippedrelu
           : value == "gelu"        ? hipsparselt_activation_type::gelu
           : value == "leakyrelu"   ? hipsparselt_activation_type::leakyrelu
           : value == "relu"        ? hipsparselt_activation_type::relu
           : value == "sigmoid"     ? hipsparselt_activation_type::sigmoid
           : value == "tanh"        ? hipsparselt_activation_type::tanh
           : value == "all"         ? hipsparselt_activation_type::all
           : value == "exp"         ? hipsparselt_activation_type::exp
                                    : static_cast<hipsparselt_activation_type>(-1);
}

HIPSPARSELT_EXPORT const char* hipsparselt_activation_type_to_string(hipsparselt_activation_type type)
{
    switch(type)
    {
    case hipsparselt_activation_type::abs:
        return "abs";
    case hipsparselt_activation_type::clippedrelu:
        return "clippedrelu";
    case hipsparselt_activation_type::exp:
        return "exp";
    case hipsparselt_activation_type::gelu:
        return "gelu";
    case hipsparselt_activation_type::leakyrelu:
        return "leakyrelu";
    case hipsparselt_activation_type::relu:
        return "relu";
    case hipsparselt_activation_type::sigmoid:
        return "sigmoid";
    case hipsparselt_activation_type::tanh:
        return "tanh";
    case hipsparselt_activation_type::all:
        return "all";
    case hipsparselt_activation_type::none:
        return "none";
    default:
        return "invalid";
    }
}
